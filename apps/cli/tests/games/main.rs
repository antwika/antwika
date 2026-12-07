//! The games, driven by scripted key events through their real
//! compositions, some on small worlds made for one case; one module per
//! game, the helpers they share here.

use antwika_composition::compose;
use antwika_domain::input::InputEvent;
use antwika_domain::world::World;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::run_ticks;
use std::path::Path;

fn data() -> MemoryData {
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games");
    MemoryData::new().with_dir(&games, "games")
}

/// The game's world, with the world file replaced when `world` is given.
fn start(game: &str, world: Option<&str>) -> (World, antwika_use_cases::wiring::Schedule) {
    start_with(game, world, None)
}

/// The game's composition text with only the systems named in `keep`
/// (D-156): each entry of its `systems` list, `(name: "...", ...)` to the
/// bracket that closes it, kept or left out.
fn only_systems(text: &str, keep: &[&str]) -> String {
    let from = text.find("systems: [").expect("a systems list") + "systems: [".len();
    let mut out = text[..from].to_string();
    let mut rest = &text[from..];
    while let Some(open) = rest.find("(name: \"") {
        let (before, entry) = rest.split_at(open);
        let mut depth = 0;
        let end = entry
            .char_indices()
            .find(|&(_, c)| {
                depth += match c {
                    '(' | '{' | '[' => 1,
                    ')' | '}' | ']' => -1,
                    _ => 0,
                };
                depth == 0
            })
            .map_or(entry.len(), |(at, _)| at + 1);
        let name = entry["(name: \"".len()..].split('"').next().unwrap_or("");
        out.push_str(before);
        if keep.contains(&name) {
            out.push_str(&entry[..end]);
        } else {
            out.push_str("()");
        }
        rest = &entry[end..];
    }
    out.push_str(rest);
    out.replace("(),", "").replace("()", "")
}

/// As [`start`], with only the systems `keep`, if given.
fn start_with(
    game: &str,
    world: Option<&str>,
    keep: Option<&[&str]>,
) -> (World, antwika_use_cases::wiring::Schedule) {
    let mut data = data();
    if let Some(world) = world {
        data = data.with(&format!("games/{game}/data/world.ron"), world);
    }
    if let Some(keep) = keep {
        let path = format!("games/{game}/compositions/{game}.ron");
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../packages/{path}")),
        )
        .unwrap();
        data = data.with(&path, only_systems(&text, keep).as_str());
    }
    let instance = compose(
        &format!("games/{game}/compositions/{game}.ron"),
        &data,
        &mut antwika_cli::host(),
    )
    .unwrap();
    (instance.world, instance.schedule)
}

fn key(tick: u64, kind: u32, pressed: bool) -> InputEvent {
    InputEvent {
        tick,
        kind,
        words: vec![u32::from(pressed)],
    }
}

fn run(
    mut world: World,
    schedule: &antwika_use_cases::wiring::Schedule,
    inputs: Vec<InputEvent>,
    ticks: u64,
) -> World {
    world.push_inputs(inputs);
    run_ticks(world, schedule, None, ticks).unwrap()
}

/// The words of a list of the minds' vocabulary; the tasks, of
/// `tasks.ron` (D-156).
fn words(list: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/colony/data/minds");
    if list == "tasks" {
        let text = std::fs::read_to_string(root.join("tasks.ron")).unwrap();
        return text
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("(name: \""))
            .filter_map(|line| line.split('"').next())
            .map(str::to_string)
            .collect();
    }
    let text = std::fs::read_to_string(root.join("vocabulary.ron")).unwrap();
    // The list's own key, not one that ends in it: `places`, not
    // `grown_places`.
    let key = format!("{list}: [");
    let from = text
        .match_indices(&key)
        .map(|(at, _)| at)
        .find(|&at| {
            text[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_')
        })
        .unwrap();
    let body = &text[from..];
    let body = &body[..body.find(']').unwrap()];
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The number of the colony's word `name` in the vocabulary's list
/// `list`: a task, a role (D-156).
fn word(list: &str, name: &str) -> u32 {
    words(list).iter().position(|word| word == name).unwrap() as u32
}

/// The catalogue's number for the kind `name` (D-137).
fn kind_number(name: &str) -> u32 {
    let kinds = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/data/content/kinds.ron"),
    )
    .unwrap();
    kinds
        .lines()
        .filter(|line| line.trim_start().starts_with("(name: \""))
        .position(|line| line.contains(&format!("(name: \"{name}\"")))
        .unwrap() as u32
}

/// What is said aloud, by topic, as `common_components::speech` numbers
/// them (D-92, D-139).
const CHAT_TOPIC: u32 = common_components::speech::CHAT;
const OFFER_TOPIC: u32 = common_components::speech::OFFER;
const WANT_TOPIC: u32 = common_components::speech::WANT;

/// The values of a component, slot by slot.
fn values(world: &World, component: &str) -> Vec<(u32, Vec<u32>)> {
    let set = world.set(world.component_id(component).unwrap()).unwrap();
    let words = set.words().max(1) as usize;
    set.slots()
        .iter()
        .copied()
        .zip(
            set.values()
                .chunks(words)
                .map(<[u32]>::to_vec)
                .chain(std::iter::repeat(vec![])),
        )
        .collect()
}

fn position(world: &World, slot: u32) -> (i32, i32) {
    let at = world
        .set(world.component_id("Position").unwrap())
        .unwrap()
        .get(slot)
        .unwrap();
    (at[0].cast_signed(), at[1].cast_signed())
}

fn count(world: &World, component: &str) -> usize {
    world
        .set(world.component_id(component).unwrap())
        .unwrap()
        .len()
}

mod pong;

mod breakout;

mod snake;

/// A component's values in reading order: by row, then column.
fn by_place(world: &World, component: &str) -> Vec<Vec<u32>> {
    let mut placed: Vec<((i32, i32), Vec<u32>)> = values(world, component)
        .into_iter()
        .map(|(slot, value)| {
            let (x, y) = position(world, slot);
            ((y, x), value)
        })
        .collect();
    placed.sort();
    placed.into_iter().map(|(_, value)| value).collect()
}

/// What the readouts of `source` spell, blanks dropped.
fn readout(world: &World, source: u32) -> String {
    let mut glyphs: Vec<(i32, u32)> = values(world, "Readout")
        .into_iter()
        .filter(|(_, value)| value[0] == source)
        .map(|(slot, value)| (position(world, slot).0, value[1]))
        .collect();
    glyphs.sort();
    glyphs
        .iter()
        .filter(|(_, glyph)| *glyph != 0)
        .map(|(_, glyph)| match glyph {
            1..=10 => char::from(b'0' + *glyph as u8 - 1),
            11 => '.',
            _ => ['K', 'M', 'B', 'T', 'Q'][*glyph as usize - 12],
        })
        .collect()
}

/// One entity of a world file: `components` and a position at `at`.
fn entity_at(id: &str, (x, y): (usize, usize), components: &str) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{{components}, "Position": {{"x": X(0), "y": Y(0)}}}})"#
    )
}

/// `columns` readout glyphs showing `source`, the first at `at`.
fn readouts(source: u32, (x, y): (usize, usize), columns: usize) -> String {
    format!(
        r#"(id: "readout-{source}", template: "readout", at: ({x}, {y}), repeat: Some((columns: {columns}, rows: 1, step: (1, 0))), set: {{"Readout": {{"source": Int({source})}}}})"#
    )
}

/// A world of `entities`, more drawn as a map whose first row is at y
/// `top` (`legend` gives a tile's components, `None` for no entity), and
/// `instances`.
fn world_from_map(
    name: &str,
    mut entities: Vec<String>,
    (map, top): (&[&str], usize),
    mut legend: impl FnMut(char) -> Option<String>,
    instances: &[String],
) -> String {
    for (row, line) in map.iter().enumerate() {
        for (x, tile) in line.chars().enumerate() {
            if let Some(components) = legend(tile) {
                entities.push(entity_at(
                    &format!("tile-{x}-{row}"),
                    (x, row + top),
                    &components,
                ));
            }
        }
    }
    format!(
        r#"(name: "{name}", entities: [{}], instances: [{}])"#,
        entities.join(", "),
        instances.join(", ")
    )
}

mod sudoku;

mod defense;

mod dungeon;

mod idle;

mod colony;
mod scale;
mod scenes;
mod watch;

mod platformer;

mod race;

mod ants;
mod gems;
