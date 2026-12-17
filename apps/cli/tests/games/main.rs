//! The colony, driven through its real composition, some on small
//! worlds made for one case; the helpers its modules share here.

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

mod colony;
mod scale;
mod scenes;
mod watch;
