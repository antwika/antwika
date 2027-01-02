//! The colony in scenes (D-119): each a small world of its own, made by
//! `scripts/worlds.py` from `scripts/scenes`, that a test plays twice, as
//! it is and with one thing changed, to show what that one thing does.

use super::*;
use common_components::hold::{HELD, INSIDE, LOOSE, WORN};

mod apart;
mod appeal;
mod aside;
mod beasts;
mod calm;
mod chest;
mod districts;
mod fights;
mod flow;
mod fog;
mod furnish;
mod garb;
mod heirs;
mod home;
mod leisure;
mod lives;
mod maps;
mod minds;
mod nature;
mod needs;
mod outfit;
mod plan;
mod plots;
mod polity;
mod recipes;
mod record;
mod room;
mod spill;
mod strain;
mod supply;
mod theft;
mod trade;
mod treasury;
mod waste;
mod wear;
mod whims;
mod work;

/// A scene's world, as text, to change before it starts.
#[derive(Clone)]
struct Scene(String);

impl Scene {
    /// The scene `name`, as `scripts/worlds.py` made it.
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../packages/games/colony/data/scenes/{name}.ron"
        ));
        // Its lines ended as LF, as the helpers that change it write them:
        // a checkout on Windows ends them CRLF.
        Self(std::fs::read_to_string(path).unwrap().replace("\r\n", "\n"))
    }

    /// The line of the entity `id`.
    fn line(&self, id: &str) -> &str {
        let tag = format!("(id: \"{id}\",");
        self.0
            .lines()
            .find(|line| line.trim_start().starts_with(&tag))
            .unwrap()
    }

    /// The scene with `field` of `component` on the entity `id` set to
    /// `value`, as the world file writes it, `Int(3)` say.
    fn with(self, id: &str, component: &str, field: &str, value: &str) -> Self {
        let line = self.line(id).to_string();
        let from = line.find(&format!("\"{component}\": {{")).unwrap();
        let key = format!("\"{field}\": ");
        let at = from + line[from..].find(&key).unwrap() + key.len();
        // The value runs to the bracket that closes its first.
        let mut depth = 0;
        let end = at
            + line[at..]
                .char_indices()
                .find(|&(_, c)| {
                    depth += match c {
                        '(' => 1,
                        ')' => -1,
                        _ => 0,
                    };
                    c == ')' && depth == 0
                })
                .unwrap()
                .0
            + 1;
        let changed = format!("{}{value}{}", &line[..at], &line[end..]);
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with every pool a well's, its water clean (D-322) and
    /// nothing on its tag, where a test is of another thing than nature's
    /// water or its price.
    fn clean_pools(self) -> Self {
        self.wells_at(0)
    }

    /// The scene with every pool a well's, a coin a draught on its tag
    /// and a box for the coins (D-326).
    fn priced_wells(self) -> Self {
        self.wells_at(1)
    }

    /// The scene with every pool a well's, `price` coins a draught.
    fn wells_at(self, price: u32) -> Self {
        Self(self.0.replace(
            r#""Pool": {}"#,
            &format!(
                r#""Pool": {{"clean": Bool(true), "price": Int({price})}}, "Container": {{"capacity": Int(2)}}"#
            ),
        ))
    }

    /// The scene with a well at `(x, y)` on the first level, full of
    /// clean water (D-322), so that the plan builds no other first.
    fn well_at(self, (x, y): (i32, i32)) -> Self {
        let well = format!(
            r#"(id: "well", at: ({x}, {y}), components: {{"Pool": {{"clean": Bool(true), "price": Int(1)}}, "Container": {{"capacity": Int(2)}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            offer("pools")
        );
        self.work_add(&well)
    }

    /// The scene without the entity `id`.
    #[allow(dead_code)]
    fn without(self, id: &str) -> Self {
        let line = format!("{}\n", self.line(id));
        Self(self.0.replacen(&line, "", 1))
    }

    /// The slot the entity `id` has once the scene starts: its place
    /// among the world's entities.
    fn slot(&self, id: &str) -> u32 {
        let mut entities = self
            .0
            .lines()
            .filter(|line| line.trim_start().starts_with("(id: \""));
        let tag = format!("(id: \"{id}\",");
        entities
            .position(|line| line.trim_start().starts_with(&tag))
            .unwrap() as u32
    }

    /// The scene played under the plan's ladder (D-332), not the
    /// weighing architect the colony plays (D-349): for the cases the
    /// ladder's own rungs are about.
    fn ladder(self) -> Self {
        Self(format!("{LADDER}{}", self.0))
    }

    /// The colony's composition text, the plan's ladder if the scene
    /// says so.
    fn composition(&self, keep: Option<&[&str]>) -> String {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/games/colony/compositions/colony.ron"),
        )
        .unwrap();
        let text = if self.0.starts_with(LADDER) {
            text.replace("\"weigh\": 1", "\"weigh\": 0")
        } else {
            text
        };
        keep.map_or(text.clone(), |keep| crate::only_systems(&text, keep))
    }

    /// The scene and its composition, started.
    fn start(&self, keep: Option<&[&str]>) -> (World, antwika_use_cases::wiring::Schedule) {
        // `DUMP=FILE` writes the scene as a world, to be watched in the
        // viewer with `WORLD=FILE` (D-530).
        if let Ok(file) = std::env::var("DUMP") {
            std::fs::write(file, &self.0).unwrap();
        }
        let path = "games/colony/compositions/colony.ron";
        let composition = self.composition(keep);
        let data = data()
            .with("games/colony/data/world.ron", self.0.as_str())
            .with(path, composition.as_str());
        let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
        (instance.world, instance.schedule)
    }

    /// The scene started and played for `ticks`.
    fn play(&self, ticks: u64) -> World {
        record::record(&self.0, Some(&self.composition(None)), ticks);
        let (world, schedule) = self.start(None);
        run(world, &schedule, vec![], ticks)
    }

    /// The scene played for `ticks` with only the systems `keep`, so that
    /// a test runs what it is about and nothing else (D-156).
    fn play_with(&self, ticks: u64, keep: &[&str]) -> World {
        record::record(&self.0, Some(&self.composition(Some(keep))), ticks);
        let (world, schedule) = self.start(Some(keep));
        run(world, &schedule, vec![], ticks)
    }

    /// The scene played for `ticks` under the colony's composition with
    /// its text changed by `edit`, a setting say (D-245).
    fn play_composed(&self, ticks: u64, edit: impl Fn(&str) -> String) -> World {
        let path = "games/colony/compositions/colony.ron";
        let text = edit(&self.composition(None));
        record::record(&self.0, Some(&text), ticks);
        let data = data()
            .with("games/colony/data/world.ron", self.0.as_str())
            .with(path, text.as_str());
        let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
        run(instance.world, &instance.schedule, vec![], ticks)
    }

    /// The scene played a tick at a time until `done`, at most `ticks`:
    /// the world then, and whether it came to pass (D-156).
    fn play_until(&self, ticks: u64, done: impl Fn(&World) -> bool) -> (World, bool) {
        let composition = self.composition(None);
        let (mut world, schedule) = self.start(None);
        for played in 0..ticks {
            if done(&world) {
                record::record(&self.0, Some(&composition), played);
                return (world, true);
            }
            world = run(world, &schedule, vec![], 1);
        }
        record::record(&self.0, Some(&composition), ticks);
        let reached = done(&world);
        (world, reached)
    }
}

/// The line a scene played under the plan's ladder starts with.
const LADDER: &str = "// played under the plan's ladder\n";

impl Scene {
    /// The scene with `count` rooms begun in the rock north of the hall,
    /// out of the dwarves' reach: each a door, and the room three by three
    /// beyond it marked to dig, closed round by rock (D-191, D-309), so
    /// that the plan, not short of rooms, digs and builds none (D-192).
    fn housed(self, count: i32) -> Self {
        (0..count).fold(self, |scene, at| scene.room_begun(at * 6 + 4, at))
    }

    /// The scene with its top level the surface, under the open sky, as
    /// the colony's is (D-463): a scene's is a cavern like the rest.
    fn under_the_sky(self) -> Self {
        let sky = r#""sky": 0"#;
        assert!(self.0.contains(sky), "the scene says whether it has a sky");
        Self(self.0.replacen(sky, r#""sky": 1"#, 1))
    }

    /// The scene with a room begun in the rock, its door at `(x, 5)` and
    /// the room above it, rows 2 to 4, marked to dig.
    fn room_begun(self, x: i32, at: i32) -> Self {
        let scene = self.work_add(&format!(
            r#"(id: "door-{at}", at: ({x}, 5), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Door": {{}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone-door")
        ));
        (0..9).fold(scene, |scene, tile| {
            scene.work_add(&format!(
                r#"(id: "door-{at}-dig-{tile}", at: ({}, {}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#,
                x - 1 + tile % 3,
                2 + tile / 3
            ))
        })
    }
}

/// A thing of the catalogue's `kind`, `id`, holding `energy` and `water`
/// in full, in `container`, or else lying at `at` (D-153).
fn juicy(id: &str, kind: u32, energy: u32, water: u32, place: Result<&str, (i32, i32)>) -> String {
    let (at, link) = match place {
        Ok(container) => (
            String::new(),
            format!(
                r#""Attached": {{"to": Signal(Entity("{container}")), "how": Int({INSIDE})}}, "#
            ),
        ),
        Err((x, y)) => (
            format!("at: ({x}, {y}), "),
            format!(r#""Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "#),
        ),
    };
    format!(
        r#"(id: "{id}", {at}components: {{"Stack": {{"kind": Int({kind}), "count": Int(1)}}, "Energy": {{"amount": Int({energy}), "most": Int({energy})}}, "Water": {{"amount": Int({water}), "most": Int({water})}}, {link}"Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
    )
}

/// What a thing offers, as the world file writes it: to be one of the
/// minds' set of places `set` (D-161).
fn offer(set: &str) -> String {
    format!(r#""Offer": {{"set": Int({})}}"#, word("places", set))
}

/// The value of `component` on `slot`, if it has it.
fn value(world: &World, component: &str, slot: u32) -> Option<Vec<u32>> {
    values(world, component)
        .into_iter()
        .find(|(at, _)| *at == slot)
        .map(|(_, value)| value)
}

/// The coins in the till: the count of each stack in it.
fn till(world: &World, scene: &Scene) -> u32 {
    let till = scene.slot("till");
    values(world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind_number("coin")
                && value(world, "Attached", *slot).is_some_and(|link| link[0] == till)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}
