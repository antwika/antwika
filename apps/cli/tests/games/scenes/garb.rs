//! What dwarves wear (D-166): a thing to wear in its pack a dwarf puts
//! on, one where it wears nothing yet; its finery lifts its mood; and
//! with coins to spare it wants the finest it could wear.

use super::*;

/// How the thing `id` hangs in `world`: what from, and how.
fn hangs(world: &World, scene: &Scene, id: &str) -> (u32, u32) {
    let link = value(world, "Attached", scene.slot(id)).unwrap();
    (link[0], link[2])
}

#[test]
fn a_dwarf_puts_on_what_it_carries_to_wear_one_thing_where_it_wears_it() {
    // A smith with two rings in its pack, and a hood.
    let scene = Scene::new("barter")
        .work_stack("ring", "gold-ring", 1, "backpack-1")
        .work_stack("ring-2", "silver-ring", 1, "backpack-1")
        .work_stack("hood", "miners-hood", 1, "backpack-1");
    let world = scene.play(120);
    let worn = (scene.slot("dwarf-1"), WORN);
    assert_eq!(hangs(&world, &scene, "ring"), worn);
    assert_eq!(hangs(&world, &scene, "hood"), worn);
    // One ring on its fingers: the other stays in its pack.
    assert_eq!(
        hangs(&world, &scene, "ring-2"),
        (scene.slot("backpack-1"), INSIDE)
    );
}

#[test]
fn what_a_dwarf_wears_lifts_its_mood_by_its_finery() {
    let scene = Scene::new("barter");
    let mood =
        |scene: &Scene| value(&scene.play(600), "Mood", scene.slot("dwarf-1")).unwrap()[0] as i32;
    let plain = mood(&scene);
    let crowned = mood(
        &scene
            .clone()
            .work_stack("crown", "ruby-crown", 1, "backpack-1"),
    );
    assert!(crowned > plain, "{crowned} > {plain}");
}

#[test]
fn a_dwarf_with_coins_to_spare_wants_the_finest_thing_it_could_wear() {
    // A miner and a smith, who has a gold ring and a copper one to sell:
    // the miner, with coins to spare, would wear the gold.
    let scene = Scene::new("barter")
        .work_stack("ring", "gold-ring", 1, "backpack-1")
        .work_stack("ring-2", "copper-ring", 1, "backpack-1");
    // What it first says it wants.
    let wanted = |scene: &Scene| {
        let want = |world: &World| value(world, "Barter", scene.slot("dwarf-0")).unwrap()[3];
        let (world, _) = scene.play_until(60, |world| want(world) != 0);
        want(&world)
    };
    let rich = scene.clone().with("coin-0", "Stack", "count", "Int(100)");
    assert_eq!(wanted(&rich), kind_number("gold-ring"));
    // With a few, the copper; with none, nothing to wear.
    let few = scene.clone().with("coin-0", "Stack", "count", "Int(4)");
    assert_eq!(wanted(&few), kind_number("copper-ring"));
}
