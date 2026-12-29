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

impl Scene {
    /// The scene with `dwarf` wearing a thing of `kind` with room for
    /// `room` things (D-525).
    fn worn(self, id: &str, kind: &str, room: u32, dwarf: &str) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int({room})}}, "Owner": {{"by": Signal(Entity("{dwarf}"))}}, "Attached": {{"to": Signal(Entity("{dwarf}")), "how": Int({WORN})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        ))
    }
}

/// Where `thing` is: how it is held, and whose body it is on.
fn on(world: &World, thing: u32) -> (u32, u32) {
    let link = value(world, "Attached", thing).unwrap();
    (link[2], link[0])
}

#[test]
fn a_dwarf_with_no_pack_belt_or_flask_takes_them_off_the_bench_and_owns_them() {
    // The architect has a belt already, or it would have this one.
    let scene = bare()
        .worn("belt-a", "leather-belt", 3, "dwarf-0")
        .work_add(&ready(
            "pack",
            "backpack",
            r#""Container": {"capacity": Int(5)}, "#,
        ))
        .work_add(&ready(
            "belt",
            "leather-belt",
            r#""Container": {"capacity": Int(3)}, "#,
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
fn a_belt_on_a_stockpile_is_put_on_and_anothers_strewn_elsewhere_left() {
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
    // Another's is left where it was put down.
    let owned = lies(false);
    let line = owned.line("belt").to_string();
    let its = line.replacen(
        r#""Attached": {"#,
        r#""Owner": {"by": Signal(Entity("workshop-2"))}, "Attached": {"#,
        1,
    );
    assert_ne!(its, line);
    assert!(!put_on(&Scene(owned.0.replacen(&line, &its, 1))));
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

#[test]
fn a_pack_with_more_room_takes_the_place_of_one_with_less_and_what_it_held() {
    // D-525: the mason wears a pack of one place, its flask in it; on the
    // bench is one of five. It puts that on, its flask moved over, and
    // lays the old one down, nobody's.
    let scene = bare()
        .worn("belt-a", "leather-belt", 3, "dwarf-0")
        .worn("small", "backpack", 1, "dwarf-1")
        .work_stack("coins", "coin", 4, "small")
        .work_add(&ready(
            "pack",
            "backpack",
            r#""Container": {"capacity": Int(5)}, "#,
        ));
    let [small, pack, coins, mason] =
        ["small", "pack", "coins", "dwarf-1"].map(|id| scene.slot(id));
    let (world, changed) = scene.play_until(1500, |world| {
        on(world, pack) == (WORN, mason) && on(world, small).0 != WORN
    });
    assert!(
        changed,
        "{:?}",
        [small, pack, coins].map(|thing| on(&world, thing))
    );
    assert_eq!(on(&world, coins), (INSIDE, pack), "its coins moved over");
    let later = scene.play(world.tick() + 60);
    assert!(value(&later, "Owner", small).is_none(), "cast off");
}

#[test]
fn a_pack_worn_through_is_emptied_into_another_and_gone() {
    // D-525: the mason's pack wears as the mason walks with its coins in
    // it. Two steps from past use, it holds nothing new; a sound one on
    // the bench takes its place, and emptied, the old one is no more.
    let nearly = 17_998;
    let fresh = Scene::new("plan-pair").housed(2).work_add(&ready(
        "pack",
        "backpack",
        r#""Container": {"capacity": Int(6)}, "#,
    ));
    let line = fresh.line("backpack-1").to_string();
    let old = line.replacen(
        r#""Container": {"#,
        &format!(r#""Wear": {{"used": Int({nearly})}}, "Container": {{"#),
        1,
    );
    assert_ne!(old, line);
    let scene = Scene(fresh.0.replacen(&line, &old, 1));
    let [had, pack, mason] = ["backpack-1", "pack", "dwarf-1"].map(|id| scene.slot(id));
    let walked = value(&fresh.play(600), "Wear", had).unwrap()[0];
    assert!(walked > 0, "worn by walking with coins in it");
    assert_eq!(on(&fresh.play(600), had), (WORN, mason), "sound, worn on");
    let (world, through) = scene.play_until(3000, |world| value(world, "Stack", had).is_none());
    assert!(through, "{:?}", on(&world, had));
    assert_eq!(on(&world, pack), (WORN, mason));
    // What it held is not gone with it.
    let coins = |world: &World| -> u32 {
        let coin = kind_number("coin");
        let all = values(world, "Stack").into_iter();
        all.filter(|(_, stack)| stack[0] == coin)
            .map(|(_, stack)| stack[1])
            .sum()
    };
    assert_eq!(coins(&world), coins(&fresh.play(0)));
}

#[test]
fn trousers_have_pockets_for_small_things_and_coins_go_there_first() {
    // D-526: a miner in work trousers, by the jeweller's bench: the gem it
    // digs goes in a pocket, and its pay too.
    let miner = Scene::new("work-jeweller").worn("trousers", "work-trousers", 2, "dwarf-0");
    let trousers = miner.slot("trousers");
    let pocketed = |world: &World, kind: &str| {
        values(world, "Stack")
            .into_iter()
            .filter(|(_, stack)| stack[0] == kind_number(kind))
            .any(|(thing, _)| {
                value(world, "Attached", thing).is_some_and(|link| link[0] == trousers)
            })
    };
    let (_, gem) = miner.play_until(3000, |world| pocketed(world, "rough-gem"));
    assert!(gem, "a gem in its pocket");
    let paid = Scene::new("treasury")
        .treasury_arrears("dwarf-1", 12, 1)
        .worn("trousers", "work-trousers", 2, "dwarf-1");
    let in_pocket = |world: &World| -> u32 {
        let trousers = paid.slot("trousers");
        let all = values(world, "Stack").into_iter();
        all.filter(|(_, stack)| stack[0] == kind_number("coin"))
            .filter(|(thing, _)| {
                value(world, "Attached", *thing).is_some_and(|link| link[0] == trousers)
            })
            .map(|(_, stack)| stack[1])
            .sum()
    };
    assert_eq!(in_pocket(&paid.play(300)), 12);
}

#[test]
fn a_mason_with_no_pack_builds_with_the_blocks_in_its_hand_and_lays_down_the_rest() {
    // D-525: three blocks in its hand, a cairn's two at the mark.
    let blocks = format!(
        r#"(id: "blocks", components: {{"Stack": {{"kind": Int({}), "count": Int(3)}}, "Attached": {{"to": Signal(Entity("dwarf-1-hand-0")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone-block")
    );
    let scene =
        bare()
            .work_add(&blocks)
            .work_add(&super::room::marked("coffer-mark", 14, (28, 14)));
    let blocks_lying = |world: &World| -> u32 {
        let all = values(world, "Stack").into_iter();
        all.filter(|(_, stack)| stack[0] == kind_number("stone-block"))
            .filter(|(thing, _)| {
                value(world, "Attached", *thing).is_some_and(|link| link[2] == LOOSE)
            })
            .map(|(_, stack)| stack[1])
            .sum()
    };
    let (world, built) = scene.play_until(1500, |world| !values(world, "Coffer").is_empty());
    assert!(built);
    assert_eq!(blocks_lying(&scene.play(world.tick() + 1)), 1);
}
