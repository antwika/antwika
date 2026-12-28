//! Dwarves that came with nothing fit themselves out (D-516).

use super::*;

/// One of `kind` in the mason's bench's store, with `more` components.
fn ready(id: &str, kind: &str, more: &str) -> String {
    format!(
        r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, {more}"Attached": {{"to": Signal(Entity("workshop-2")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number(kind)
    )
}

/// An architect and a mason, the mason with nothing but its pick.
fn bare() -> Scene {
    let scene = Scene::new("plan-pair").housed(2);
    ["backpack-1", "coin-1", "waterskin-1"]
        .into_iter()
        .fold(scene, Scene::without)
}

/// Where `thing` is: how it is held, and whose body it is on.
fn on(world: &World, thing: u32) -> (u32, u32) {
    let link = value(world, "Attached", thing).unwrap();
    (link[2], link[0])
}

#[test]
fn a_dwarf_with_no_pack_belt_or_flask_takes_them_off_the_bench_and_owns_them() {
    let scene = bare()
        .work_add(&ready(
            "pack",
            "backpack",
            r#""Container": {"capacity": Int(5)}, "#,
        ))
        .work_add(&ready(
            "belt",
            "leather-belt",
            r#""Container": {"capacity": Int(2)}, "#,
        ))
        .work_add(&ready(
            "flask",
            "waterskin",
            r#""Water": {"amount": Int(0), "most": Int(1200)}, "Drink": {"from": Signal(None)}, "#,
        ));
    let [pack, belt, flask, mason] = ["pack", "belt", "flask", "dwarf-1"].map(|id| scene.slot(id));
    let (world, fitted) = scene.play_until(1500, |world| {
        on(world, pack) == (WORN, mason)
            && on(world, belt) == (WORN, mason)
            && on(world, flask) == (INSIDE, pack)
    });
    assert!(
        fitted,
        "{:?}",
        [pack, belt, flask].map(|thing| on(&world, thing))
    );
    for thing in [pack, belt, flask] {
        assert_eq!(value(&world, "Owner", thing).unwrap()[0], mason);
    }
    // A coin or more for each, on its account.
    let spent = value(&world, "Account", mason).unwrap()[14];
    assert!(spent >= 3, "{spent}");
}

#[test]
fn a_belt_on_a_stockpile_is_put_on_and_one_strewn_elsewhere_left() {
    // Off a crowded bench it is carried to a stockpile, and found there.
    let lies = |pile: bool| {
        let belt = format!(
            r#"(id: "belt", at: (22, 14), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(2)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("leather-belt")
        );
        let scene = Scene::new("plan-pair").housed(2).work_add(&belt);
        if pile {
            scene.work_add(&super::room::marked("pile", 3, (22, 14)))
        } else {
            scene
        }
    };
    let put_on = |scene: &Scene| {
        let belt = scene.slot("belt");
        scene.play_until(600, |world| on(world, belt).0 == WORN).1
    };
    assert!(put_on(&lies(true)));
    assert!(!put_on(&lies(false)));
}

#[test]
fn with_nothing_to_carry_coins_in_a_dwarf_leaves_its_pay_and_is_in_no_arrears() {
    // The second dwarf is owed twelve, that lie in the coffer (D-458).
    let owed = Scene::new("treasury").treasury_arrears("dwarf-1", 12, 0);
    let bare = ["backpack-1", "coin-1", "waterskin-1"]
        .into_iter()
        .fold(owed.clone(), Scene::without);
    let fetches = |scene: &Scene| {
        let slot = scene.slot("dwarf-1");
        let task = |world: &World| value(world, "Mind", slot).unwrap()[0];
        let (_, fetches) = scene.play_until(300, |world| task(world) == word("tasks", "collect"));
        fetches
    };
    assert!(fetches(&owed));
    assert!(!fetches(&bare));
}
