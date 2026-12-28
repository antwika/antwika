//! Waste, the soil it turns to, what grows on that, and how it all smells
//! (D-511, D-512).

use super::room::marked;
use super::*;
use game_colony::appeal;

/// `count` of `kind` lying loose at `(x, y)`.
fn lying(id: &str, kind: &str, count: u32, (x, y): (i32, i32)) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number(kind)
    )
}

/// How many of `kind` there are.
fn many(world: &World, kind: &str) -> u32 {
    let stacks = values(world, "Stack").into_iter();
    let its = stacks.filter(|(_, stack)| stack[0] == kind_number(kind));
    its.map(|(_, stack)| stack[1]).sum()
}

/// How the tile `at` smells.
fn smell(world: &World, at: (i32, i32, i32)) -> Option<i64> {
    let (x, y, z) = at;
    let chunk = [x.div_euclid(16), y.div_euclid(16), z].map(i32::cast_unsigned);
    let kept = values(world, "Smell");
    let (_, words) = kept.iter().find(|(_, words)| words[..3] == chunk)?;
    appeal::at(words, at)
}

#[test]
fn a_meal_leaves_scraps_that_smell_and_are_carried_to_the_heap() {
    // Scraps lying in the hall, and a stockpile tile kept for anything.
    let scene = Scene::new("carry-pair")
        .work_add(&lying("scraps", "food-scraps", 1, (17, 11)))
        .work_add(&marked("pile", 3, (19, 13)));
    let near = smell(&scene.play_with(60, &["smell"]), (17, 11, 0)).unwrap();
    let far = smell(&scene.play_with(60, &["smell"]), (19, 13, 0)).unwrap();
    assert!(near < far && far < 0, "{near} {far}");
    // Where the architect lays out a stockpile, they are carried to it.
    let hall =
        Scene::new("plan-pair")
            .housed(2)
            .work_add(&lying("scraps", "food-scraps", 1, (21, 13)));
    let on_pile = |world: &World| {
        let there = value(world, "Tile", hall.slot("scraps"));
        let marks = values(world, "Mark").into_iter();
        let mut piles = marks.filter(|(_, mark)| mark[0] == 3);
        piles.any(|(slot, _)| value(world, "Tile", slot) == there)
    };
    assert!(hall.play_until(2500, on_pile).1, "carried to the heap");
}

#[test]
fn waste_on_a_heap_turns_to_soil_and_strewn_under_the_sky_is_gone() {
    // Six on the stockpile and one beside it: at the first turn two of the
    // heap are one of soil; under the open sky what is strewn goes in time.
    let scene = Scene::new("carry-pair")
        .work_add(&marked("pile", 3, (19, 13)))
        .work_add(&lying("heap", "food-scraps", 6, (19, 13)))
        .work_add(&lying("strewn", "food-scraps", 1, (16, 11)));
    let after = |scene: &Scene, ticks| {
        let world = scene.play_with(ticks, &["compost"]);
        (many(&world, "food-scraps"), many(&world, "fertile-soil"))
    };
    assert_eq!(after(&scene, 1), (5, 1));
    let sky = scene.under_the_sky();
    let (left, soil) = after(&sky, 600 * 12);
    assert_eq!((left, soil), (0, 3), "all of it");
}

#[test]
fn below_the_surface_a_crop_comes_up_on_soil_laid_out_and_nowhere_else() {
    // Soil sown with mushrooms on level 1, in a passage dug.
    let soil = format!(
        r#"(id: "plot", at: (20, 14), components: {{"Soil": {{"crop": Int({})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#,
        kind_number("mushroom")
    );
    let scene = Scene::new("plan-below")
        .work_dig(1, |(x, y)| (18..=24).contains(&x) && y == 14)
        .work_stair((18, 14));
    let grown = |scene: &Scene| -> Vec<[u32; 3]> {
        let world = scene.play_with(3000, &["sprout", "energy"]);
        let growing = values(&world, "Grow").into_iter();
        let at = growing.filter_map(|(slot, _)| value(&world, "Tile", slot));
        at.map(|tile| [tile[0], tile[1], tile[2]])
            .filter(|tile| tile[2] == 1)
            .collect()
    };
    assert_eq!(grown(&scene), Vec::<[u32; 3]>::new());
    assert_eq!(grown(&scene.work_add(&soil)), [[20, 14, 1]]);
}
