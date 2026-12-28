//! Furniture put where it serves (D-498): carried to the place the plan
//! marks, set down or hung there to stay, and sat on to eat.

use super::room::{left_at, marked};
use super::*;

/// The plan's mark for a place to furnish.
const FIT: u32 = 16;
/// What a seat furnishes a place as.
const SEAT: u32 = 1;

/// A place at `(x, y)` marked for a thing of `kind`.
fn fit_marked(id: &str, kind: &str, at: (i32, i32)) -> String {
    let what = kind_number(kind);
    marked(id, FIT, at).replacen("\"what\": Int(0)", &format!("\"what\": Int({what})"), 1)
}

/// Where a thing of `kind` is fitted, if any is.
fn fitted(world: &World, kind: &str) -> Option<[u32; 2]> {
    values(world, "Fitted").into_iter().find_map(|(thing, _)| {
        let tile = value(world, "Tile", thing)?;
        let of = value(world, "Stack", thing)?[0] == kind_number(kind);
        of.then_some([tile[0], tile[1]])
    })
}

/// A mason and an architect housed, in a hall with a stair down from it.
fn hall() -> Scene {
    Scene::new("plan-fit")
        .housed(2)
        .work_dig(1, |at| at == (25, 16))
        .work_stair((25, 16))
}

#[test]
fn a_chair_is_carried_to_the_place_the_plan_marks_and_stays() {
    // A chair lies at one end of the hall and is wanted at the other: it
    // is carried there and set down, no other made; and there it stays,
    // though it is nobody's and a chair is wanted elsewhere again.
    let scene = hall()
        .work_add(&left_at("chair", "timber-chair", (24, 15)))
        .work_add(&fit_marked("place", "timber-chair", (18, 15)));
    let chair = |world: &World| fitted(world, "timber-chair");
    let (world, set) = scene.play_until(3000, |world| chair(world).is_some());
    assert!(set, "set down");
    assert_eq!(chair(&world), Some([18, 15]));
    let later = scene.play(world.tick() + 1200);
    assert_eq!(chair(&later), Some([18, 15]));
    let marks = values(&later, "Mark");
    assert!(marks.iter().all(|(_, mark)| mark[0] != FIT), "rubbed out");
}

#[test]
fn a_portrait_is_hung_on_the_wall_and_seen_from_the_hall() {
    // On the rock of the hall's north wall, by one who stands before it.
    let scene = hall()
        .work_add(&left_at("portrait", "portrait", (24, 15)))
        .work_add(&fit_marked("place", "portrait", (18, 11)));
    let hung = |world: &World| fitted(world, "portrait");
    let (world, done) = scene.play_until(3000, |world| hung(world).is_some());
    assert!(done, "hung");
    assert_eq!(hung(&world), Some([18, 11]));
}

#[test]
fn a_portrait_whose_wall_is_gone_falls_and_is_hung_no_more() {
    // Hung on rock it stays; where the rock was dug from behind it, it
    // lies, a thing like any other.
    let hung = |(x, y): (i32, i32)| {
        let put = format!(
            r#"components: {{"Fitted": {{"fitting": Int(3), "x": Int({x}), "y": Int({y}), "z": Int(0)}}, "#
        );
        let line = left_at("portrait", "portrait", (x, y)).replacen("components: {", &put, 1);
        let world = hall().work_add(&line).play_with(3, &["dig"]);
        let portrait = kind_number("portrait");
        let there = values(&world, "Stack")
            .iter()
            .filter(|(_, stack)| stack[0] == portrait)
            .count();
        (fitted(&world, "portrait").is_some(), there)
    };
    assert_eq!((hung((18, 11)), hung((18, 14))), ((true, 1), (false, 1)));
}

#[test]
fn a_dwarf_carries_its_food_to_a_seat_and_eats_it_there_the_gladder() {
    // A roast in the hearth's store and a chair three tiles off: with it
    // set out as a seat, the dwarf eats there; lying as it fell, where it
    // stands. Seated, it is the gladder.
    let chair = |seat: bool| {
        let put = if seat {
            format!(
                r#""Fitted": {{"fitting": Int({SEAT}), "x": Int(19), "y": Int(12), "z": Int(0)}}, "#
            )
        } else {
            String::new()
        };
        left_at("chair", "timber-chair", (19, 12)).replacen(
            "components: {",
            &format!("components: {{{put}"),
            1,
        )
    };
    let ate = |seat: bool| {
        let scene = Scene::new("needs-seat")
            .work_food("roast", "roast", 1200, "workshop-3")
            .work_add(&chair(seat));
        let mouthful = |world: &World| {
            values(world, "Attached").iter().any(|(thing, link)| {
                value(world, "Mouth", link[0]).is_some()
                    && link[2] == HELD
                    && value(world, "Energy", *thing).is_some()
            })
        };
        let (world, eating) = scene.play_until(1200, mouthful);
        assert!(eating, "eats");
        let walker = value(&world, "Walker", scene.slot("dwarf-0")).unwrap();
        [walker[0], walker[1]]
    };
    assert_eq!(ate(true), [19, 12]);
    assert_ne!(ate(false), [19, 12]);
}

#[test]
fn a_chest_promised_to_a_room_is_not_sold_where_it_was_made() {
    // The hall's first dwarf has a goblet to put away, and a chest of the
    // colony's lies by: with none wanted, it buys that; wanted in a room,
    // it is left for whoever carries it there.
    let owned = |wanted: bool| {
        let goblet = format!(
            r#"(id: "goblet", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-0"))}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("gold-goblet")
        );
        let chest = left_at("chest", "timber-chest", (16, 12)).replacen(
            "components: {",
            r#"components: {"Container": {"capacity": Int(8)}, "#,
            1,
        );
        let scene = Scene::new("home").work_add(&chest).work_add(&goblet);
        let scene = if wanted {
            scene.work_add(&fit_marked("place", "timber-chest", (16, 16)))
        } else {
            scene
        };
        let chest = scene.slot("chest");
        let sold = |world: &World| value(world, "Owner", chest).is_some();
        scene.play_until(600, sold).1
    };
    assert_eq!((owned(false), owned(true)), (true, false));
}

#[test]
fn the_colonys_own_coffer_is_no_chest_to_furnish_a_room_with() {
    // The colony's coffer in the hall is a stone one, and a stone one is
    // wanted at its other end: it stays where it is. One that is no
    // coffer of the colony's is carried there. Before, the colony's was
    // too.
    let set = |colonys: bool| {
        let mark = if colonys { r#""Coffer": {}, "# } else { "" };
        let coffer = left_at("stone-coffer", "stone-coffer", (24, 15)).replacen(
            "components: {",
            &format!(r#"components: {{{mark}"Container": {{"capacity": Int(8)}}, "#),
            1,
        );
        let scene =
            hall()
                .work_add(&coffer)
                .work_add(&fit_marked("place", "stone-coffer", (18, 15)));
        scene
            .play_until(3000, |world| fitted(world, "stone-coffer").is_some())
            .1
    };
    assert_eq!((set(false), set(true)), (true, false));
}
