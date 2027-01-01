//! How desirable each place is to be at (D-499), as the map of it shows.

use super::room::left_at;
use super::*;
use game_colony::appeal;

/// What the map says of `at`: none where it says nothing.
fn desire(world: &World, at: (i32, i32, i32)) -> Option<i64> {
    let (x, y, z) = at;
    let chunk = [x.div_euclid(16), y.div_euclid(16), z].map(i32::cast_unsigned);
    let kept = values(world, "Appeal");
    let (_, words) = kept.iter().find(|(_, words)| words[..3] == chunk)?;
    appeal::at(words, at)
}

/// The scene once every chunk has had its turn, only the map worked out.
fn mapped(scene: &Scene) -> World {
    scene.play_with(60, &["appeal"])
}

#[test]
fn a_place_is_the_more_desirable_the_more_beautiful_what_is_seen_from_it() {
    // A hall of eight by three with a marble statue at its west end: by it
    // a dwarf gains what beauty can give at most; at the far end, out of
    // sight of it, nothing; and rock is no place to be.
    let scene = Scene::new("decor");
    let statue = scene
        .clone()
        .work_add(&left_at("statue", "marble-statue", (15, 12)));
    let (bare, fine) = (mapped(&scene), mapped(&statue));
    assert_eq!(desire(&bare, (17, 12, 0)), Some(0));
    assert_eq!(desire(&fine, (17, 12, 0)), Some(120));
    assert_eq!(desire(&fine, (22, 12, 0)), Some(0), "too far to see it");
    assert_eq!(desire(&fine, (17, 5, 0)), None, "rock");
}

#[test]
fn a_place_strewn_bloody_wet_or_under_the_open_sky_is_the_less_desirable() {
    let scene = Scene::new("decor");
    let here = (20, 12, 0);
    let at = |scene: &Scene| desire(&mapped(scene), here).unwrap();
    let with = |line: &str| at(&scene.clone().work_add(line));
    let lying = |what: &str| {
        format!(
            r#"(id: "it", at: (20, 12), components: {{{what}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    assert!(
        with(&left_at("block", "stone-block", (19, 12))) < 0,
        "strewn"
    );
    assert!(
        with(&lying(
            r#""Blood": {"left": Int(9000), "much": Int(40), "size": Int(3)}"#
        )) < 0,
        "bloody"
    );
    let puddle = r#""Puddle": {}, "Water": {"amount": Int(50), "most": Int(0)}"#;
    assert_eq!(with(&lying(puddle)), -20, "wet feet, a point a tick");
    assert!(at(&scene.clone().under_the_sky()) < 0, "the open sky");
}

#[test]
fn below_the_surface_a_place_no_torch_lights_is_the_less_desirable() {
    let scene = Scene::new("plan-below").work_dig(1, |(x, y)| (18..=30).contains(&x) && y == 14);
    let torch = r#"(id: "torch", at: (18, 14), components: {"Torch": {}, "Light": {"radius": Int(5), "fuel": Int(9000), "most": Int(9000)}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}, "Position": {"x": X(0), "y": Y(0), "z": Int(1)}}),"#;
    let world = mapped(&scene.work_add(torch));
    assert_eq!(desire(&world, (20, 14, 1)), Some(0), "lit");
    assert_eq!(desire(&world, (28, 14, 1)), Some(-14), "dark");
}
