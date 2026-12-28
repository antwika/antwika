//! Water running over the ground (D-497), in the colony: spilled, it
//! spreads over the floor and stands level; a cistern the plan marks is
//! cut, and a drain bored through a pool's bed fills it.

use super::room::marked;
use super::*;

/// The plan's marks for a cistern and a drain.
const CISTERN: u32 = 17;
const DRAIN: u32 = 18;

/// A pool of nature's, or a cistern, `id`, at `(x, y)` on level `z`,
/// holding `water` of 2,000, no earth seeping into it.
pub(super) fn basin(id: &str, (x, y): (i32, i32), z: i32, water: u32) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int({water}), "most": Int(2000)}}, "Basin": {{}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#,
        offer("pools")
    )
}

/// The water `id` holds.
fn holds(world: &World, scene: &Scene, id: &str) -> u32 {
    value(world, "Water", scene.slot(id)).unwrap()[0]
}

/// The water on each tile of floor.
fn floor(world: &World) -> Vec<((u32, u32, u32), u32)> {
    values(world, "Puddle")
        .into_iter()
        .filter_map(|(slot, _)| {
            let tile = value(world, "Tile", slot)?;
            Some(((tile[0], tile[1], tile[2]), value(world, "Water", slot)?[0]))
        })
        .collect()
}

#[test]
fn water_poured_out_on_a_floor_runs_out_over_it_till_it_only_clings() {
    // 2,000 on a tile of a hall, and only water running: deep at first, it
    // spreads until no tile holds more than clings, three hundred and what a
    // fifth of a difference no longer moves; none is lost but what dries.
    let puddle = r#"(id: "flood", at: (20, 14), components: {"Puddle": {"depth": Int(2)}, "Water": {"amount": Int(2000), "most": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair").work_add(puddle);
    let early = scene.play_with(1, &["water"]);
    let lying = floor(&early);
    let fifth = |&(_, water): &(_, u32)| (399..=400).contains(&water);
    assert!(lying.len() == 5 && lying.iter().all(fifth), "{lying:?}");
    let depths = values(&early, "Puddle");
    assert!(depths.iter().all(|(_, puddle)| puddle[0] <= 1), "shallows");
    let world = scene.play_with(300, &["water"]);
    let lying = floor(&world);
    assert!(lying.len() > 5, "{lying:?}");
    assert!(lying.iter().all(|&(_, water)| water <= 360), "{lying:?}");
    let all: u32 = lying.iter().map(|&(_, water)| water).sum();
    assert!((1500..=2000).contains(&all), "{all}");
    let depths = values(&world, "Puddle");
    assert!(depths.iter().all(|(_, puddle)| puddle[0] == 0), "puddles");
}

#[test]
fn water_runs_down_a_stair_to_the_level_below() {
    let puddle = r#"(id: "flood", at: (20, 14), components: {"Puddle": {}, "Water": {"amount": Int(2000), "most": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-below")
        .work_dig(1, |(x, y)| (18..=22).contains(&x) && y == 14)
        .work_stair((20, 14))
        .work_add(puddle);
    let lying = floor(&scene.play_with(200, &["water"]));
    let below: u32 = lying
        .iter()
        .filter(|((_, _, z), _)| *z == 1)
        .map(|&(_, water)| water)
        .sum();
    assert!(below > 150, "{lying:?}");
}

#[test]
fn a_mason_cuts_a_cistern_where_the_plan_marks_one() {
    // Of one block: a basin with room for as much as a pool, dry.
    let scene = Scene::new("plan-pair")
        .housed(2)
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(&marked("place", CISTERN, (20, 15)));
    let cut = |world: &World| values(world, "Basin").first().map(|&(slot, _)| slot);
    let (world, done) = scene.play_until(3000, |world| cut(world).is_some());
    assert!(done, "cut");
    let slot = cut(&world).unwrap();
    assert_eq!(value(&world, "Tile", slot).unwrap()[..2], [20, 15]);
    assert_eq!(value(&world, "Water", slot).unwrap(), [0, 2000]);
    assert!(value(&world, "Pool", slot).is_some() && value(&world, "Solid", slot).is_some());
}

#[test]
fn a_drain_bored_through_a_pools_bed_fills_the_cistern_below_and_no_more() {
    // Two pools side by side, a cistern under one of them: the drain is
    // bored once the cistern is there, and never while there is none.
    let pools = Scene::new("plan-below")
        .housed(1)
        .work_stack("blocks", "stone-block", 6, "workshop-2")
        .work_dig(1, |(x, y)| (20..=22).contains(&x) && y == 14)
        .work_add(&basin("pool-a", (22, 14), 0, 2000))
        .work_add(&basin("pool-b", (22, 15), 0, 2000))
        .work_add(&marked("bore", DRAIN, (22, 14)));
    let bored = |world: &World| !values(world, "Drain").is_empty();
    let (_, early) = pools.play_until(1500, bored);
    assert!(!early, "nothing to run into");
    let scene = pools.work_add(&basin("cistern", (22, 14), 1, 0));
    let (world, done) = scene.play_until(3000, bored);
    assert!(done, "bored");
    let later = scene.play(world.tick() + 600);
    let [a, b, below] = ["pool-a", "pool-b", "cistern"].map(|id| holds(&later, &scene, id));
    assert!(below > 1800, "{below}");
    assert!(a.abs_diff(b) < 60 && a > 700, "{a} {b}");
    assert!(floor(&later).iter().all(|&((.., z), _)| z == 0), "no flood");
}

#[test]
fn no_cistern_is_cut_where_it_would_shut_the_floor_beyond_it_off() {
    // Marked halfway down a passage off the hall, it would wall in whoever
    // was past it, with water beside and nothing to eat: the mark is
    // withdrawn. At the passage's end it is cut.
    let marked_at = |x: i32| {
        Scene::new("plan-pair")
            .housed(2)
            .work_dig(0, |(x, y)| (29..=31).contains(&x) && y == 14)
            .work_stack("blocks", "stone-block", 3, "workshop-2")
            .work_add(&marked("place", CISTERN, (x, 14)))
    };
    let world = marked_at(30).play(5);
    let left = |world: &World| {
        let marks = values(world, "Mark");
        marks.iter().any(|(_, mark)| mark[0] == CISTERN)
    };
    assert!(!left(&world), "withdrawn");
    assert!(left(&marked_at(31).play(5)), "it stays");
    let cut = |world: &World| !values(world, "Basin").is_empty();
    assert!(marked_at(31).play_until(3000, cut).1, "cut");
}

/// The plan's marks for a well, a pipe and a valve.
const WELL: u32 = 4;
const PIPE: u32 = 19;
const VALVE: u32 = 20;

/// The mark `kind` at `(x, y)`, on an entity of its own name.
fn planned(kind: u32, (x, y): (i32, i32)) -> String {
    marked(&format!("mark-{kind}-{x}-{y}"), kind, (x, y))
}

#[test]
fn a_well_is_built_over_a_shaft_and_filled_through_pipes_from_a_springs_valve() {
    // D-503: a full pool, a valve beside it, three pipes and a well, all to
    // build. The water led to the shaft is what the well holds, and the
    // valve leaves the pool a quarter of its own.
    let scene = Scene::new("plan-below")
        .housed(2)
        .work_stack("blocks", "stone-block", 8, "workshop-2")
        .work_add(&basin("pool-a", (18, 16), 0, 2000))
        .work_add(&planned(VALVE, (19, 16)))
        .work_add(&planned(PIPE, (20, 16)))
        .work_add(&planned(PIPE, (21, 16)))
        .work_add(&planned(PIPE, (22, 16)))
        .work_add(&planned(WELL, (23, 16)));
    let full = |world: &World| {
        let wells = values(world, "Lift");
        let first = wells
            .first()
            .and_then(|&(slot, _)| value(world, "Water", slot));
        first.is_some_and(|water| water[0] > 200)
    };
    let (world, done) = scene.play_until(6000, full);
    assert!(done, "the well fills: {:?}", values(&world, "Mark"));
    let later = scene.play(world.tick() + 300);
    let shaft = values(&later, "Basin").into_iter().find(|&(slot, _)| {
        value(&later, "Pool", slot).is_none() && value(&later, "Tile", slot).unwrap()[2] == 1
    });
    assert!(shaft.is_some(), "a shaft on the level below");
    let left = holds(&later, &scene, "pool-a");
    assert!((480..=560).contains(&left), "{left}");
    assert!(
        floor(&later).iter().all(|&(_, water)| water < 300),
        "no flood"
    );
}

#[test]
fn a_dwarf_works_a_pump_that_raises_the_water_below_to_the_well() {
    // The spring is on the level below, under the pump; a well's shaft
    // beside the pump's one pipe is dry.
    let place = |id: &str, (x, y, z): (i32, i32, i32), what: &str| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{{what}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#
        )
    };
    let scene = Scene::new("plan-below")
        .housed(1)
        .work_add(&basin("spring", (20, 14), 1, 2000))
        .work_add(&place(
            "pump",
            (20, 14, 0),
            r#""Pump": {"rate": Int(20)}, "Drink": {"from": Signal(None)}, "Water": {"amount": Int(0), "most": Int(600)}, "Solid": {}"#,
        ))
        .work_add(&place("pipe", (21, 14, 0), r#""Pipe": {}"#))
        .work_add(&place(
            "well",
            (22, 14, 0),
            r#""Lift": {"rate": Int(20)}, "Pool": {"clean": Bool(true), "price": Int(1)}, "Water": {"amount": Int(0), "most": Int(2000)}, "Solid": {}"#,
        ))
        .work_add(&place(
            "shaft",
            (22, 14, 1),
            r#""Basin": {}, "Water": {"amount": Int(0), "most": Int(2000)}"#,
        ));
    let (world, done) = scene.play_until(4000, |world| holds(world, &scene, "well") > 400);
    assert!(done, "{:?}", values(&world, "Water").len());
    assert!(holds(&world, &scene, "spring") < 1700);
}

#[test]
fn a_pump_is_built_over_a_spring_of_the_level_below_and_worked() {
    // Of blocks; with an empty barrel at first, which a dwarf fills from the
    // spring once it stands.
    let scene = Scene::new("plan-below")
        .housed(1)
        .work_stack("blocks", "stone-block", 4, "workshop-2")
        .work_add(&basin("spring", (24, 14), 1, 2000))
        .work_add(&planned(21, (24, 14)));
    let filled = |world: &World| {
        let pumps = values(world, "Pump");
        let first = pumps
            .first()
            .and_then(|&(slot, _)| value(world, "Water", slot));
        first.is_some_and(|water| water[0] >= 200)
    };
    let (world, done) = scene.play_until(5000, filled);
    assert!(
        done,
        "{:?} {:?}",
        values(&world, "Pump"),
        values(&world, "Mark")
    );
    let drawn = 2000 - holds(&world, &scene, "spring");
    assert!((200..=600).contains(&drawn), "{drawn}");
}

#[test]
fn a_dwarf_at_a_pump_whose_barrel_is_full_leaves_it() {
    let pump = r#"(id: "pump", at: (24, 14), components: {"Pump": {"rate": Int(20)}, "Drink": {"from": Signal(None)}, "Water": {"amount": Int(600), "most": Int(600)}, "Solid": {}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-below")
        .housed(1)
        .work_add(&basin("spring", (24, 14), 1, 2000))
        .work_add(pump);
    let line = scene.line("dwarf-0").to_string();
    let from = line.find(r#""aid": Signal(None)"#).unwrap();
    let at_it = format!(
        r#"{}"aid": Signal(Entity("pump")){}"#,
        &line[..from],
        &line[from + r#""aid": Signal(None)"#.len()..]
    );
    let task = word("tasks", "pump");
    let from = at_it.find(r#""Mind": {"#).unwrap() + r#""Mind": {"#.len();
    let rest = &at_it[from..];
    // Its task said over, whatever it was.
    let rest = rest.strip_prefix(r#""task": Int(0), "#).unwrap_or(rest);
    let at_it = format!(r#"{}"task": Int({task}), {rest}"#, &at_it[..from]);
    let scene = Scene(scene.0.replacen(&line, &at_it, 1));
    let slot = scene.slot("dwarf-0");
    let world = scene.play(2);
    assert_ne!(value(&world, "Mind", slot).unwrap()[0], task);
    assert_eq!(holds(&world, &scene, "spring"), 2000, "none drawn");
}
