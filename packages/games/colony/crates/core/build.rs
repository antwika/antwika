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
    let dir = root.join("../../data/schemas");
    println!("cargo::rerun-if-changed={}", dir.display());
    let code = antwika_codegen::generate_dir(&dir).unwrap_or_else(|error| panic!("{error}"));
    let out_dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let out = Path::new(&out_dir);
    std::fs::write(out.join("components.rs"), code).expect("OUT_DIR is writable");
    let vocabulary = root.join("../../data/minds/vocabulary.ron");
    println!("cargo::rerun-if-changed={}", vocabulary.display());
    let text = std::fs::read_to_string(&vocabulary).expect("the vocabulary is there");
    let tasks = root.join("../../data/minds/tasks.ron");
    println!("cargo::rerun-if-changed={}", tasks.display());
    let tasks = std::fs::read_to_string(&tasks).expect("the tasks are there");
    let places = root.join("../../data/minds/places.ron");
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
    for (module, file) in [
        ("kinds", "kinds.ron"),
        ("workshops", "workshops.ron"),
        ("fittings", "fittings.ron"),
    ] {
        let path = root.join("../../data/content").join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("the content is there");
        content.push_str(&named(module, &text));
        if module == "workshops" {
            content.push_str(&zoned(&text));
        }
    }
    // The areas (D-501), with the area each workshop's zone goes in.
    let read = |file: &str| {
        let path = root.join("../../data/content").join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        std::fs::read_to_string(&path).expect("the content is there")
    };
    content.push_str(&laid_out(&read("areas.ron"), &read("workshops.ron")));
    let thoughts = read("thoughts.ron");
    content.push_str(&named("thoughts", &thoughts));
    content.push_str(&weighing(&thoughts));
    content.push_str(&named("pasts", &read("pasts.ron")));
    content.push_str(&named("hopes", &read("hopes.ron")));
    content.push_str(&worn_to_carry(&read("kinds.ron")));
    content.push_str(&smelling(
        &read("smells.ron"),
        &read("kinds.ron"),
        &read("workshops.ron"),
    ));
    content.push_str(&fighting(&read("moves.ron")));
    std::fs::write(out.join("content.rs"), content).expect("OUT_DIR is writable");
    let layout = root.join("../../data/content/layout.ron");
    println!("cargo::rerun-if-changed={}", layout.display());
    let text = std::fs::read_to_string(&layout).expect("the layout's tiles are there");
    std::fs::write(out.join("layout.rs"), layout_rules(&text)).expect("OUT_DIR is writable");
}

/// The strings of a list, `["a", "b"]`, as written between the quotes.
fn strings(list: &str) -> Vec<String> {
    list.trim_matches(['[', ']'])
        .split(',')
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Rust for `layout.ron` (D-332): the tiles, each a constant by its place
/// in `tiles` and a `Rule`; the socket pairs that fit; each pattern's
/// letters as the tiles they may be, a mask of bits, so that a tile a
/// letter names that is not there fails to build.
fn layout_rules(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim())
        .collect();
    let tiles: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.starts_with("(name: ") && line.contains("sides: "))
        .collect();
    let names: Vec<String> = tiles
        .iter()
        .map(|line| {
            field(line, "name")
                .expect("a tile is named")
                .trim_matches('"')
                .to_string()
        })
        .collect();
    assert!(names.len() <= 64, "at most 64 tiles, one bit each");
    let number = |name: &str| {
        names
            .iter()
            .position(|known| known == name)
            .unwrap_or_else(|| panic!("no tile `{name}` in layout.ron"))
    };
    let mask = |list: &str| -> u64 {
        strings(list)
            .iter()
            .fold(0, |mask, name| mask | (1_u64 << number(name)))
    };
    let mut code = String::from("#[allow(dead_code)]\npub mod tiles {\n");
    for (place, name) in names.iter().enumerate() {
        writeln!(
            code,
            "    pub const {}: u32 = {place};",
            name.to_uppercase().replace('-', "_")
        )
        .unwrap();
    }
    code.push_str("}\n/// The tiles, by their number (D-332).\npub const RULES: &[Rule] = &[\n");
    for line in &tiles {
        let on = match field(line, "on")
            .expect("a tile says its ground")
            .trim_matches('"')
        {
            "rock" => "ROCK",
            "floor" => "FLOOR",
            "taken" => "TAKEN",
            "wall" => "WALL",
            "any" => "ROCK | FLOOR",
            other => panic!("no ground `{other}`"),
        };
        let mark = field(line, "mark").map_or("NO_MARK".to_string(), |mark| {
            format!("crate::{}_MARK", mark.trim_matches('"').to_uppercase())
        });
        writeln!(
            code,
            "    Rule {{ on: {on}, sides: *b{}, mark: {mark}, what: {}, weight: {} }},",
            field(line, "sides").expect("a tile says its sides"),
            field(line, "what").unwrap_or("0"),
            field(line, "weight").unwrap_or("1"),
        )
        .unwrap();
    }
    code.push_str(
        "];\n/// The sockets that fit each other (D-332).\npub const FITS: &[(u8, u8)] = &[\n",
    );
    let fits = lines
        .iter()
        .find_map(|line| field(line, "fits"))
        .expect("the layout says what fits");
    for pair in strings(fits) {
        let pair = pair.as_bytes();
        writeln!(
            code,
            "    (b'{}', b'{}'),",
            pair[0] as char, pair[2] as char
        )
        .unwrap();
    }
    code.push_str("];\n/// What each letter of a pattern may be (D-332).\npub const LETTERS: &[(u8, u64)] = &[\n");
    for line in lines.iter().filter(|line| line.starts_with("(letter: ")) {
        let letter = field(line, "letter").expect("a letter").trim_matches('"');
        let tiles = field(line, "tiles").expect("a letter's tiles");
        writeln!(code, "    (b'{letter}', {:#x}),", mask(tiles)).unwrap();
    }
    code.push_str("];\n");
    for line in lines
        .iter()
        .filter(|line| line.starts_with("(name: ") && line.contains("rows: "))
    {
        let name = field(line, "name")
            .expect("a pattern is named")
            .trim_matches('"');
        let rows: Vec<String> = strings(field(line, "rows").expect("a pattern's rows"));
        writeln!(
            code,
            "/// The pattern `{name}` (D-332).\npub const {}: Pattern = Pattern {{ rows: &{rows:?}, one: {:#x} }};",
            name.to_uppercase().replace('-', "_"),
            field(line, "one").map_or(0, mask),
        )
        .unwrap();
    }
    // Every bedroom's pattern, which the architect weighs alike (D-347).
    let bedrooms: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("(name: ") && line.contains("rows: "))
        .filter_map(|line| field(line, "name"))
        .map(|name| name.trim_matches('"'))
        .filter(|name| name.starts_with("bedroom"))
        .map(|name| name.to_uppercase().replace('-', "_"))
        .collect();
    writeln!(
        code,
        "/// Every bedroom's pattern (D-347).\npub const BEDROOMS: &[Pattern] = &[{}];",
        bedrooms.join(", ")
    )
    .unwrap();
    code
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
    let mut code = String::from("#[allow(dead_code)]\npub mod tasks {\n");
    for (number, (name, _)) in entries.iter().enumerate() {
        writeln!(
            code,
            "    pub const {}: u32 = {number};",
            name.to_uppercase()
        )
        .unwrap();
    }
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    writeln!(code, "    pub const NAMES: &[&str] = &{names:?};").unwrap();
    let work: Vec<String> = entries
        .iter()
        .filter(|(_, work)| *work)
        .map(|(name, _)| name.to_uppercase())
        .collect();
    writeln!(code, "    /// The tasks that are work (D-143).").unwrap();
    writeln!(code, "    pub const WORK: &[u32] = &[{}];", work.join(", ")).unwrap();
    for (constant, key, what) in [
        (
            "URGENT",
            "urgent: true",
            "what no other task holds a mind from",
        ),
        ("POST", "post: true", "what is never done"),
        ("ALONE", "alone: true", "for one mind at a time"),
    ] {
        let named: Vec<String> = text
            .lines()
            .map(|line| line.split("//").next().unwrap_or("").trim_start())
            .filter(|line| line.contains(key))
            .filter_map(|line| line.strip_prefix("(name: \"")?.split('"').next())
            .map(str::to_uppercase)
            .collect();
        writeln!(code, "    /// The tasks that are {what} (D-482).").unwrap();
        writeln!(
            code,
            "    pub const {constant}: &[u32] = &[{}];",
            named.join(", ")
        )
        .unwrap();
    }
    code.push_str("}\n");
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
         pub const GATHERED: &[crate::tasks::Gathered] = &[\n",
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
    let mut code = format!("#[allow(dead_code)]\npub mod {module} {{\n");
    let names = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter_map(|line| line.strip_prefix("(name: \""))
        .filter_map(|line| line.split('"').next());
    for (number, name) in names.enumerate() {
        let constant = name.to_uppercase().replace('-', "_");
        writeln!(code, "    pub const {constant}: u32 = {number};").unwrap();
    }
    code.push_str("}\n");
    code
}

/// Rust for the workshops' zones (D-421): `ZONE`, each workshop's zone
/// by its place in `zones: [...]`, and `LOUD`, whether it is loud.
fn zoned(text: &str) -> String {
    let zones: Vec<String> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim())
        .find_map(|line| line.strip_prefix("zones:"))
        .map(|list| strings(list.trim().trim_end_matches(',')))
        .unwrap_or_default();
    let (mut zone, mut loud) = (Vec::new(), Vec::new());
    for line in text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter(|line| line.starts_with("(name: \""))
    {
        let of = line
            .split("zone: \"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .and_then(|name| zones.iter().position(|zone| zone == name))
            .unwrap_or(0);
        zone.push(of.to_string());
        loud.push(line.contains("loud: true").to_string());
    }
    format!(
        "#[allow(dead_code)]\npub mod zones {{\n    pub const ZONE: [u32; {n}] = [{}];\n    pub const LOUD: [bool; {n}] = [{}];\n}}\n",
        zone.join(", "),
        loud.join(", "),
        n = zone.len()
    )
}

/// Rust for the areas (D-501): a constant for each by its place, their
/// `NAMES`, `SHARES`, whether each is `FAR` or `LOUD`, and `OF_ZONE`, the
/// area of each zone of the workshops by its place in their `zones`.
fn laid_out(areas: &str, workshops: &str) -> String {
    let lines: Vec<&str> = areas
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter(|line| line.starts_with("(name: \""))
        .collect();
    let names: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.split('"').nth(1))
        .collect();
    let zones = workshops
        .lines()
        .find_map(|line| line.trim().strip_prefix("zones:"))
        .map(|list| strings(list.trim().trim_end_matches(',')))
        .expect("the workshops say their zones");
    let of_zone: Vec<String> = zones
        .iter()
        .map(|zone| {
            let area = lines
                .iter()
                .position(|line| strings(field(line, "zones").unwrap_or("[]")).contains(zone));
            area.expect("each zone is some area's").to_string()
        })
        .collect();
    let mut code = String::from("#[allow(dead_code)]\npub mod areas {\n");
    for (number, name) in names.iter().enumerate() {
        writeln!(
            code,
            "    pub const {}: u32 = {number};",
            name.to_uppercase()
        )
        .unwrap();
    }
    let count = names.len();
    let shares: Vec<&str> = lines
        .iter()
        .map(|line| field(line, "shares").expect("an area says its shares"))
        .collect();
    let said = |key: &str| {
        let of: Vec<String> = lines
            .iter()
            .map(|line| line.contains(key).to_string())
            .collect();
        of.join(", ")
    };
    writeln!(code, "    pub const NAMES: [&str; {count}] = {names:?};").unwrap();
    writeln!(
        code,
        "    pub const SHARES: [[u32; 4]; {count}] = [{}];",
        shares.join(", ")
    )
    .unwrap();
    writeln!(
        code,
        "    pub const FAR: [bool; {count}] = [{}];",
        said("far: true")
    )
    .unwrap();
    writeln!(
        code,
        "    pub const LOUD: [bool; {count}] = [{}];",
        said("loud: true")
    )
    .unwrap();
    writeln!(
        code,
        "    pub const OF_ZONE: [u32; {}] = [{}];\n}}",
        of_zone.len(),
        of_zone.join(", ")
    )
    .unwrap();
    code
}

/// Rust for how things smell (D-512): the `REACH`, how the `BLOOD` and a
/// `CORPSE` smell, and the `KINDS` and `WORKSHOPS` that smell of anything,
/// each its number and how.
/// How much each thought weighs (D-527), in the order of their numbers.
fn weighing(thoughts: &str) -> String {
    let each = thoughts
        .lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("(name: \""))
        .map(|line| field(line, "weight").expect("what it weighs"));
    format!(
        "/// How much each thought weighs (D-527).\npub const THOUGHTS_WEIGH: &[u32] = &[{}];\n",
        each.collect::<Vec<_>>().join(", ")
    )
}

fn worn_to_carry(kinds: &str) -> String {
    let lines = kinds
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter(|line| line.starts_with("(name: \""));
    let of = |on: &str| -> String {
        let worn = format!("garb: (\"{on}\"");
        lines
            .clone()
            .enumerate()
            .filter(|(_, line)| line.contains(&worn) && line.contains("holds: ("))
            .map(|(number, _)| number.to_string())
            .collect::<Vec<String>>()
            .join(", ")
    };
    format!(
        "/// The kinds worn to carry things in (D-525), by where: packs, belts\n/// and what has pockets.\n#[allow(dead_code)]\npub mod carriers {{\n    pub const PACKS: &[u32] = &[{}];\n    pub const BELTS: &[u32] = &[{}];\n    pub const POCKETS: &[u32] = &[{}];\n}}\n",
        of("back"),
        of("belt"),
        of("legs")
    )
}

/// How things smell, as `data/content/smells.ron` has it (D-512).
fn smelling(smells: &str, kinds: &str, workshops: &str) -> String {
    let named = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.split("//").next().unwrap_or("").trim_start())
            .filter(|line| line.starts_with("(name: \""))
            .filter_map(|line| line.split('"').nth(1).map(String::from))
            .collect()
    };
    let one = |key: &str| {
        smells
            .lines()
            .find_map(|line| line.trim().strip_prefix(&format!("{key}: ")))
            .map(|value| value.trim_end_matches(',').to_string())
            .expect("the smells say it")
    };
    let split = smells.find("workshops: [").expect("the workshops' smells");
    let list = |text: &str, of: &[String]| -> String {
        let each = text
            .lines()
            .map(|line| line.split("//").next().unwrap_or("").trim_start())
            .filter(|line| line.starts_with("(name: \""))
            .map(|line| {
                let name = line.split('"').nth(1).expect("a name");
                let at = of.iter().position(|it| it == name);
                let at = at.unwrap_or_else(|| panic!("{name}, which smells, is there"));
                format!("({at}, {})", field(line, "smells").expect("how it smells"))
            });
        each.collect::<Vec<String>>().join(", ")
    };
    format!(
        "#[allow(dead_code)]\npub mod smells {{\n    pub const REACH: u32 = {};\n    pub const BLOOD: i32 = {};\n    pub const CORPSE: i32 = {};\n    pub const PLOT: i32 = {};\n    pub const KINDS: &[(u32, i32)] = &[{}];\n    pub const WORKSHOPS: &[(u32, i32)] = &[{}];\n}}\n",
        one("reach"),
        one("blood"),
        one("corpse"),
        one("plot"),
        list(&smells[..split], &named(kinds)),
        list(&smells[split..], &named(workshops)),
    )
}

/// Rust for `moves.ron` (D-584): each move a constant by its place, and a row
/// of what it has, the part it is made with as a number of its own.
fn fighting(text: &str) -> String {
    let lines = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter(|line| line.starts_with("(name: \""));
    let mut code = String::from("#[allow(dead_code)]\npub mod moves {\n");
    let mut rows = Vec::new();
    for (number, line) in lines.enumerate() {
        let name = line.split('"').nth(1).expect("a name").to_uppercase();
        writeln!(code, "    pub const {name}: u32 = {number};").unwrap();
        let by = field(line, "by").expect("what it is made with");
        let by = ["any", "fists", "foot", "mouth", "hand", "held"]
            .iter()
            .position(|it| *it == by.trim_matches('"'))
            .unwrap_or_else(|| panic!("{name} is made with {by}, which nothing has"));
        let has = [
            "reach", "lands", "after", "power", "odds", "wild", "push", "floors", "strikes",
            "least", "most",
        ];
        let has = has.map(|key| field(line, key).unwrap_or_else(|| panic!("{name}'s {key}")));
        rows.push(format!("[{by}, {}]", has.join(", ")));
    }
    let rows = rows.join(", ");
    writeln!(code, "    pub const ALL: &[[u32; 12]] = &[{rows}];\n}}").unwrap();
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
        writeln!(code, "#[allow(dead_code)]\npub mod {key} {{").unwrap();
        for (number, name) in names.iter().enumerate() {
            writeln!(
                code,
                "    pub const {}: u32 = {number};",
                name.to_uppercase()
            )
            .unwrap();
        }
        writeln!(code, "    pub const NAMES: &[&str] = &{names:?};\n}}").unwrap();
        rest = &rest[close + 1..];
    }
    code
}
