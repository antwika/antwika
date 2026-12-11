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
