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
    let mut data = data();
    if let Some(world) = world {
        data = data.with(&format!("games/{game}/data/world.ron"), world);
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

mod platformer;

mod race;

mod ants;
mod gems;
