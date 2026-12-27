//! Fog (D-293): what the colony's dwarves have seen of the ground it
//! knows; the rest is under fog.

use super::*;

/// Whether the colony in `world` knows the tile `(x, y, z)`.
fn known(world: &World, (x, y, z): (i32, i32, i32)) -> bool {
    values(world, "Known").iter().any(|(_, rows)| {
        rows[..3] == [x.div_euclid(16), y.div_euclid(16), z].map(i32::cast_unsigned)
            && rows[3 + y.rem_euclid(16) as usize] >> x.rem_euclid(16) & 1 == 1
    })
}

#[test]
fn a_dwarf_makes_known_what_it_sees_and_not_what_rock_hides() {
    // A dwarf at the west end of a hall, a pocket of floor two tiles
    // south, behind a wall of rock.
    let scene = Scene::new("fog");
    let at = value(&scene.play_with(0, &[]), "Position", scene.slot("dwarf-0")).unwrap();
    let (x, y) = (at[0] as i32, at[1] as i32);
    let world = scene.play_with(1, &["discover"]);
    // The hall to its far end, and the rock face over the pocket.
    assert!(known(&world, (x, y, 0)));
    assert!(known(&world, (x + 6, y, 0)));
    assert!(known(&world, (x, y + 1, 0)));
    // Not the pocket behind it, nor a level no dwarf is on.
    assert!(!known(&world, (x, y + 2, 0)));
    assert!(!known(&world, (x, y, 1)));
}

#[test]
fn a_dwarf_heeds_nothing_under_fog() {
    // A hungry dwarf beside the hearth, a roast in its store, and its
    // colony knowing nothing yet: seeing the hearth beside it, it eats;
    // seeing only its own tile, the hearth is under fog, and the roast
    // is left (D-293).
    let scene = Scene::new("work-hearth")
        .with("dwarf-0", "Energy", "amount", "Int(600)")
        .work_food("roast", "roast", 1200, "workshop-3");
    let scene = Scene(scene.0.replace("Int(65535)", "Int(0)"));
    let left = |sight: u32| {
        let world = scene.play_composed(300, |text| {
            text.replace(
                r#""sight": 8, "every": 10"#,
                &format!(r#""sight": {sight}, "every": 10"#),
            )
        });
        values(&world, "Stack")
            .iter()
            .any(|(_, stack)| stack[0] == kind_number("roast"))
    };
    assert!(!left(8), "seen: eaten");
    assert!(left(0), "under fog: left");
}

#[test]
fn a_dwarf_sees_down_a_stair_it_sees() {
    // The hall copied below, a stair down at its far end: the dwarf sees
    // the stair, and down it the level below round its foot (D-293);
    // without the stair, nothing below.
    let scene = Scene::new("fog").work_level(0, 1, true);
    let at = value(&scene.play_with(0, &[]), "Position", scene.slot("dwarf-0")).unwrap();
    let (x, y) = (at[0] as i32, at[1] as i32);
    let below = |scene: &Scene| known(&scene.play_with(1, &["discover"]), (x + 5, y, 1));
    assert!(below(&scene.clone().work_stair((x + 6, y))));
    assert!(!below(&scene));
}

#[test]
fn a_dwarf_that_makes_no_headway_gives_up_where_it_goes_for_a_while() {
    // The dwarf headed for the pocket beyond the wall, which no way leads
    // to: it makes no headway, and after its patience it gives up the
    // pocket, set aside for a while (D-298). Only acting, it chooses
    // nothing else meanwhile.
    let scene = Scene::new("fog");
    let at = value(&scene.play_with(0, &[]), "Position", scene.slot("dwarf-0")).unwrap();
    let (x, y) = (at[0] as i32, at[1] as i32);
    let line = scene.line("dwarf-0").to_string();
    let headed = line
        .replacen(
            r#""Destination": {}"#,
            &format!(
                r#""Destination": {{"x": Int({x}), "y": Int({}), "set": Bool(true)}}"#,
                y + 2
            ),
            1,
        )
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "eat")),
            1,
        );
    let scene = Scene(scene.0.replacen(&line, &headed, 1));
    let dwarf = scene.slot("dwarf-0");
    let world = |ticks| scene.play_with(ticks, &["tasks", "walk"]);
    let set = |world: &World| value(world, "Destination", dwarf).unwrap()[2] == 1;
    assert!(set(&world(200)), "patient yet");
    let late = world(400);
    assert!(!set(&late), "given up");
    let mind = value(&late, "Mind", dwarf).unwrap();
    assert_eq!(
        mind[14..17],
        [x as u32, (y + 2) as u32, 0],
        "the pocket set aside"
    );
}

#[test]
fn a_place_set_aside_is_not_chosen_while_it_is() {
    // A hungry dwarf by the hearth, a roast in its store: with the
    // hearth's tile set aside, given up on (D-298), it leaves the roast
    // be; without, it eats it.
    let scene = Scene::new("work-hearth")
        .with("dwarf-0", "Energy", "amount", "Int(600)")
        .work_food("roast", "roast", 1200, "workshop-3");
    let hearth = value(
        &scene.play_with(0, &[]),
        "Position",
        scene.slot("workshop-3"),
    )
    .unwrap();
    let line = scene.line("dwarf-0").to_string();
    let aside = line.replacen(
        r#""Mind": {"#,
        &format!(
            r#""Mind": {{"shun_x": Int({}), "shun_y": Int({}), "shun_until": Int(100000), "#,
            hearth[0], hearth[1]
        ),
        1,
    );
    let left = |scene: &Scene| {
        values(&scene.play(300), "Stack")
            .iter()
            .any(|(_, stack)| stack[0] == kind_number("roast"))
    };
    assert!(!left(&scene), "eaten");
    assert!(
        left(&Scene(scene.0.replacen(&line, &aside, 1))),
        "set aside"
    );
}

#[test]
fn a_load_a_dwarf_can_bring_nowhere_it_lays_down_where_it_stands() {
    // D-496: a stone in its hand, to be carried to the pocket beyond the
    // wall, which no way leads to: its patience over, the dwarf lays it
    // down. Before, it stood with it in its hand for good.
    let scene = super::treasury::in_hand(Scene::new("fog"), "load", "stone", 1);
    let line = scene.line("dwarf-0").to_string();
    let hauling = line
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "haul")),
            1,
        )
        .replacen(
            r#""Errand": {}"#,
            r#""Errand": {"step": Int(2), "item": Signal(Entity("load")), "into": Signal(None), "x": Int(16), "y": Int(14), "z": Int(0)}"#,
            1,
        );
    assert_ne!(line, hauling);
    let scene = Scene(scene.0.replacen(&line, &hauling, 1));
    let how = |ticks| {
        let world = scene.play_with(ticks, &["tasks", "walk", "place", "grasp"]);
        value(&world, "Attached", scene.slot("load")).unwrap()[2]
    };
    assert_ne!(how(200), LOOSE, "patient yet");
    assert_eq!(how(420), LOOSE, "laid down");
}
