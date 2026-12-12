//! Rooms (D-168): floor walled in by rock and doors is a room, worth its
//! floor and what lies in it; and short of rooms for its grown dwarves,
//! the architect plans a bedroom, dug, with a door and a bed.

use super::*;

/// The rooms in `world`: each its door, its floor tiles and its worth.
fn rooms_in(world: &World) -> Vec<(u32, u32, u32)> {
    values(world, "Room")
        .into_iter()
        .map(|(_, room)| (room[0], room[7], room[8]))
        .collect()
}

#[test]
fn floor_walled_in_by_rock_and_a_door_is_a_room_worth_its_floor_and_things() {
    let scene = Scene::new("room");
    let world = scene.play_with(1, &["society"]);
    assert_eq!(rooms_in(&world), vec![(scene.slot("door-0"), 9, 9)]);
    // A cut gem lying in it, worth eight, makes it worth eight more.
    let furnished = scene.clone().work_add(&format!(
        r#"(id: "chest", at: (17, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("cut-gem")
    ));
    let world = furnished.play_with(1, &["society"]);
    assert_eq!(rooms_in(&world)[0].2, 17);
    // A room once found that is one no more is forgotten.
    let gone = scene.clone().work_add(
        r#"(id: "old-room", components: {"Room": {"door": Signal(Entity("dwarf-0")), "z": Int(0), "x0": Int(0), "y0": Int(0), "x1": Int(0), "y1": Int(0), "tiles": Int(1), "worth": Int(1)}}),"#,
    );
    assert_eq!(rooms_in(&gone.play_with(1, &["society"])).len(), 1);
    // Without its door, it is no room.
    let open = scene.clone().without("door-0");
    assert_eq!(rooms_in(&open.play_with(1, &["society"])), vec![]);
}

#[test]
fn short_of_rooms_the_architect_plans_a_bedroom_and_it_is_dug_its_door_and_bed_built() {
    // An architect and a mason in a hall, with blocks in the mason's store.
    let scene = Scene::new("plan-pair").work_stack("blocks", "stone-block", 30, "workshop-2");
    // A room three by three at least, its door built, and a bed in it.
    // Its door may be built before it is all dug, so it is looked for
    // once the bed is in.
    let bedded = |world: &World| {
        values(world, "Room").iter().any(|(_, room)| {
            room[7] >= 9
                && values(world, "Bed").iter().any(|(slot, _)| {
                    value(world, "Tile", *slot).is_some_and(|tile| {
                        (room[3]..=room[5]).contains(&tile[0])
                            && (room[4]..=room[6]).contains(&tile[1])
                    })
                })
        })
    };
    let (world, done) = scene.play_until(6000, bedded);
    assert!(done, "a bedroom with its bed");
    // No more doors than grown dwarves, a door built counting as its room
    // (D-191).
    let doors = values(&world, "Door").len();
    assert!((1..=2).contains(&doors), "{doors} doors");
}

#[test]
fn walls_built_round_open_floor_make_a_room_as_rock_does() {
    let scene = Scene::new("walled");
    let world = scene.play_with(1, &["plan", "society"]);
    assert_eq!(rooms_in(&world), vec![(scene.slot("door-0"), 9, 9)]);
}

#[test]
fn a_mason_builds_a_wall_where_the_plan_marks_one() {
    // An architect and a mason in a hall, blocks in the mason's store,
    // a wall marked on open floor.
    let mark = r#"(id: "wall-mark", at: (19, 14), components: {"Mark": {"kind": Int(6), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let (world, built) = scene.play_until(2000, |world| !values(world, "Wall").is_empty());
    assert!(built);
    let wall = values(&world, "Wall")[0].0;
    assert_eq!(value(&world, "Tile", wall).unwrap()[..2], [19, 14]);
}

#[test]
fn a_rooms_door_is_built_with_its_walls_before_the_next_rooms_walls() {
    // A wall and the door of one room marked, then a wall of the next,
    // and three blocks in the mason's store: enough for the first room's
    // wall and door, or for the two walls (D-177).
    let mark = |id: &str, kind: u32, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 14), components: {{"Mark": {{"kind": Int({kind}), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(&mark("wall-a", 6, 18))
        .work_add(&mark("door-a", 5, 19))
        .work_add(&mark("wall-b", 6, 20));
    let (world, built) = scene.play_until(3000, |world| !values(world, "Door").is_empty());
    assert!(built, "the first room's door");
    assert_eq!(
        values(&world, "Wall").len(),
        1,
        "the next room's wall waits"
    );
}

#[test]
fn a_door_is_built_whichever_way_its_room_lies() {
    // A door marked facing down into its room, the way the mark's `what`
    // says, and blocks in the mason's store. Its blueprint is the door's,
    // whatever way it faces (D-191); before, it was looked up by the way,
    // as a site's is by its workshop, found only for a door facing up,
    // and no other door was ever built.
    let mark = r#"(id: "door-a", at: (19, 14), components: {"Mark": {"kind": Int(5), "what": Int(3)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let (_, built) = scene.play_until(3000, |world| !values(world, "Door").is_empty());
    assert!(built);
}

#[test]
fn a_wall_is_not_built_beside_another_who_might_step_onto_it() {
    // An architect and a mason in a hall, blocks in the mason's store, a
    // wall marked on open floor, and the architect asleep: by its bed, or
    // beside the wall's mark. Beside it, it might step onto the mark as
    // the wall is built and be walled in, so the mason waits (D-197).
    // Before, a dwarf was walled into a wall built as it stepped there,
    // and died of thirst in it.
    let mark = r#"(id: "wall-mark", at: (19, 14), components: {"Mark": {"kind": Int(6), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let line = scene.line("dwarf-0").to_string();
    let asleep = line.replacen(
        r#""Rest": {"amount": Int(3000), "most": Int(3000)}"#,
        r#""Rest": {"amount": Int(100), "most": Int(3000), "asleep": Bool(true)}"#,
        1,
    );
    let by_bed = Scene(scene.0.replacen(&line, &asleep, 1));
    let beside = Scene(by_bed.0.replacen(
        &asleep,
        &asleep.replacen("at: (19, 12)", "at: (20, 14)", 1),
        1,
    ));
    // Built at once with the architect by its bed; beside the mark, only
    // once it has woken and gone.
    let sleeper = scene.slot("dwarf-0");
    let built = |scene: &Scene| {
        let (world, built) = scene.play_until(2000, |world| !values(world, "Wall").is_empty());
        assert!(built);
        let walker = value(&world, "Walker", sleeper).unwrap();
        (walker[0] as i32 - 19).abs() > 1 || (walker[1] as i32 - 14).abs() > 1
    };
    assert!(built(&by_bed));
    assert!(built(&beside), "built only once the architect is gone");
}

#[test]
fn a_door_whose_room_is_no_room_and_not_begun_counts_for_none() {
    // Two doors in the rock north of the hall, one for each grown dwarf.
    // With the room beyond each marked to dig and closed round by rock,
    // rooms begun, the plan is not short of rooms and marks no bedroom's
    // door; with the rooms not marked, as a room dug through since is not
    // closed, they are no rooms, and the plan marks one (D-309). Before,
    // a door counted as a room for ever, and the homeless waited for ever.
    let marks_a_door = |begun: bool| {
        let scene = if begun {
            Scene::new("plan-pair").housed(2)
        } else {
            (0..2).fold(Scene::new("plan-pair"), |scene, at| {
                scene.work_add(&format!(
                    r#"(id: "door-{at}", at: ({}, 5), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Door": {{}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                    at * 6 + 4,
                    kind_number("stone-door")
                ))
            })
        };
        let (_, marked) = scene.play_until(900, |world| {
            values(world, "Mark").iter().any(|(_, mark)| mark[0] == 5)
        });
        marked
    };
    assert!(!marks_a_door(true), "rooms begun");
    assert!(marks_a_door(false), "no rooms");
}

#[test]
fn a_dwarf_sentenced_to_the_cell_is_held_in_it_by_its_chain() {
    // The dwarf in the hall, sentenced to the cell, owing 10; the room
    // below, nobody's, the colony's cell, an iron chain lying in it: the
    // dwarf goes in and stays (D-331). With no chain there, it is not held.
    let inmate = |chain: bool| {
        let mut scene = Scene::new("room").with(
            "dwarf-0",
            "Account",
            "balance",
            r#"Int(-10), "sentence": Int(2), "until": Int(100000)"#,
        );
        if chain {
            scene = scene.work_add(&format!(
                r#"(id: "chain", at: (17, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                kind_number("iron-chain")
            ));
        }
        let world = scene.play(600);
        let walker = value(&world, "Walker", scene.slot("dwarf-0")).unwrap();
        (16..=18).contains(&walker[0]) && (14..=16).contains(&walker[1])
    };
    assert!(inmate(true), "held in the cell");
    assert!(!inmate(false), "no chain to hold it");
}

#[test]
fn an_iron_chain_in_the_anvils_store_is_a_load_for_the_colonys_cell() {
    // The room below the hall, nobody's, the colony's cell, with no chain;
    // an iron chain in the anvil's store: carrying it into the cell is the
    // most the carpenter is offered, the haul rule (16) above its mining,
    // which inertia keeps it at here; a hauler free of other work carries it
    // (D-331). With a chain lying in the cell, no such haul.
    let thought = |scene: &Scene| {
        let world = scene.play(10);
        let intent = value(&world, "Intent", scene.slot("dwarf-0")).unwrap();
        (
            intent[10],
            intent[11].cast_signed() > intent[9].cast_signed(),
        )
    };
    let scene = Scene::new("cell").work_stack("chain", "iron-chain", 1, "workshop-1");
    assert_eq!(thought(&scene), (16, true));
    let chained = scene.work_add(&format!(
        r#"(id: "cell-chain", at: (17, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("iron-chain")
    ));
    assert_ne!(thought(&chained), (16, true));
}
