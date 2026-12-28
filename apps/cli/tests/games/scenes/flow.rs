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
fn basin(id: &str, (x, y): (i32, i32), z: i32, water: u32) -> String {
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
