//! What the architect lays each level out for (D-501), as the map shows.

use super::room::marked;
use super::*;
use game_colony::district::{FOOD, LIVING, STORES};
use std::collections::BTreeMap;

/// The level as laid out at `ticks`, drawn anew every five of them, by how
/// many tiles of each area it has; with the frame `side` tiles a side.
fn laid(scene: &Scene, ticks: u64, side: u32) -> (World, BTreeMap<u32, usize>) {
    let world = scene.play_composed(ticks, |text| {
        text.replace(r#""redraw_every": 9000"#, r#""redraw_every": 5"#)
            .replace(
                r#""district_reach": 20"#,
                &format!(r#""district_reach": 20, "frame": {side}"#),
            )
    });
    let mut areas = BTreeMap::new();
    for (_, words) in values(&world, "District") {
        for byte in words[3..67].iter().flat_map(|word| word.to_le_bytes()) {
            if byte > 0 {
                *areas.entry(u32::from(byte) - 1).or_insert(0) += 1;
            }
        }
    }
    (world, areas)
}

#[test]
fn a_level_is_laid_out_for_every_area_each_by_what_stands_there() {
    // A room, a stockpile and a table there already, each draws its area.
    let room = r#"(id: "room-0", components: {"Room": {"door": Signal(Entity("door-0")), "z": Int(0), "x0": Int(16), "y0": Int(14), "x1": Int(18), "y1": Int(16), "tiles": Int(9), "worth": Int(9)}}),"#;
    let table = r#"(id: "table", at: (15, 11), components: {"Fitted": {"fitting": Int(0), "kind": Int(1), "x": Int(15), "y": Int(11), "z": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("home")
        .work_add(room)
        .work_add(table)
        .work_add(&marked("pile", 3, (19, 11)));
    let (_, areas) = laid(&scene, 3, 4);
    for area in [LIVING, STORES, FOOD] {
        assert!(areas.contains_key(&area), "{area} of {areas:?}");
    }
    // Drawn anew, it is much as it was: no area gone, none doubled.
    let (_, later) = laid(&scene, 30, 4);
    assert_eq!(
        areas.keys().collect::<Vec<_>>(),
        later.keys().collect::<Vec<_>>()
    );
    for (area, tiles) in &areas {
        assert!(later[area] * 2 > *tiles, "{area}: {tiles} {later:?}");
    }
    // With no frame to draw it on, there is no map.
    assert!(laid(&scene, 3, 1).1.is_empty());
}

/// The marks of stockpiles in `world`, by the sort of each.
fn piles(world: &World) -> Vec<u32> {
    let marks = values(world, "Mark").into_iter();
    let piles = marks.filter(|(_, mark)| mark[0] == 3);
    piles.map(|(_, mark)| mark[1]).collect()
}

#[test]
fn once_the_colony_is_old_a_stockpile_among_its_rooms_is_kept_while_it_is_the_only_one() {
    // D-665, and a grave of the graveyard (D-695), which the plan counts as well.
    let room = r#"(id: "room-0", components: {"Room": {"door": Signal(Entity("door-0")), "z": Int(0), "x0": Int(16), "y0": Int(14), "x1": Int(18), "y1": Int(16), "tiles": Int(9), "worth": Int(9)}}),"#;
    let grave = r#"(id: "cairn", at: (21, 13), components: {"Grave": {"of": Signal(None), "yard": Bool(true)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    // One wherever there is a floor for it, all of a sort.
    let all = (12..23).flat_map(|x| (11..18).map(move |y| (x, y)));
    let scene = Scene::new("home").work_add(room).work_add(grave);
    let scene = all.fold(scene, |scene, (x, y)| {
        scene.work_add(&marked(&format!("pile-{x}-{y}"), 3, (x, y)))
    });
    let world = scene.play_composed(40, |text| {
        text.replace(r#""redraw_every": 9000"#, r#""redraw_every": 5"#)
            .replace(
                r#""district_reach": 20"#,
                r#""district_reach": 20, "frame": 4"#,
            )
            .replace(
                r#""tidy_from": 12, "tidy_after": 36000"#,
                r#""tidy_from": 1, "tidy_after": 1"#,
            )
    });
    let left = piles(&world).len();
    assert!((1..77).contains(&left), "{left}");
}
