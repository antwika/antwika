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
    // A room two by two at least, the smallest bedroom (D-347), its door
    // built, and a bed in it. Its door may be built before it is all dug,
    // so it is looked for once the bed is in.
    let bedded = |world: &World| {
        values(world, "Room").iter().any(|(_, room)| {
            room[7] >= 4
                && values(world, "Bed").iter().any(|(slot, _)| {
                    value(world, "Tile", *slot).is_some_and(|tile| {
                        (room[3]..=room[5]).contains(&tile[0])
                            && (room[4]..=room[6]).contains(&tile[1])
                    })
                })
        })
    };
    // Six thousand ticks were enough till they stood otherwise at their sites and went
    // by other tiles (D-669, D-670): it was then done at 6301.
    let (world, done) = scene.play_until(8000, bedded);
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
fn a_mason_sets_a_torch_where_the_plan_marks_one() {
    // D-427: as a wall, of a block, a torch lit where it is marked.
    let mark = r#"(id: "torch-mark", at: (19, 15), components: {"Mark": {"kind": Int(12), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let (world, built) = scene.play_until(2000, |world| !values(world, "Torch").is_empty());
    assert!(built);
    let torch = values(&world, "Torch")[0].0;
    assert_eq!(value(&world, "Tile", torch).unwrap()[..2], [19, 15]);
    assert!(value(&world, "Light", torch).unwrap()[0] > 0, "lit");
}

#[test]
fn a_mason_smooths_the_rock_the_plan_marks_for_the_work_alone() {
    // D-465: a tile of the hall's north wall marked to smooth, and no
    // block anywhere: the mason dresses it where it stands, and what it
    // is seen as lies on the rock.
    let mark = r#"(id: "smooth-mark", at: (22, 11), components: {"Mark": {"kind": Int(15), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair").work_add(mark);
    let smoothed = |world: &World| {
        let kind = kind_number("smoothed-wall");
        values(world, "Stack")
            .into_iter()
            .filter(|(_, stack)| stack[0] == kind)
            .filter_map(|(thing, _)| value(world, "Tile", thing))
            .map(|tile| (tile[0], tile[1]))
            .collect::<Vec<_>>()
    };
    assert!(smoothed(&scene.play(0)).is_empty());
    let (world, done) = scene.play_until(2500, |world| !smoothed(world).is_empty());
    assert!(done, "smoothed");
    assert_eq!(smoothed(&world), [(22, 11)]);
    // Once only: the mark rubbed out, it is not smoothed again.
    let later = scene.play(world.tick() + 1500);
    assert_eq!(smoothed(&later), [(22, 11)]);
}

/// The colony's coffer.
const COFFER: &str = r#"(id: "coffer", at: (27, 15), components: {"Coffer": {}, "Offer": {"set": Int(23)}, "Stack": {"kind": Int(430), "count": Int(1)}, "Attached": {"to": Signal(None), "how": Int(0)}, "Container": {"capacity": Int(100000)}, "Lock": {"key": Signal(None), "slot": Bool(true)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;

#[test]
fn the_first_coffer_a_mason_builds_is_the_colonys_and_its_treasurer_gets_the_key() {
    // D-521: a colony starts with none; the first is no branch, and the
    // key to it is cut for the treasurer.
    let mark = r#"(id: "coffer-mark", at: (19, 15), components: {"Mark": {"kind": Int(14), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    assert!(values(&scene.play(0), "Coffer").is_empty());
    let bearer = |world: &World| {
        let (coffer, words) = values(world, "Coffer").into_iter().next()?;
        assert_eq!(words[0], 0, "no branch");
        let opens = values(world, "Opens");
        let key = opens.iter().find(|(_, opens)| opens[0] == coffer)?.0;
        let pack = value(world, "Attached", key)?[0];
        Some(value(world, "Attached", pack)?[0])
    };
    let (world, keyed) = scene.play_until(6000, |world| bearer(world).is_some());
    assert!(keyed, "built, and a key cut for it");
    let polity = values(&world, "Polity")[0].1.clone();
    assert_eq!(polity[4], bearer(&world).unwrap(), "{polity:?}");
}

#[test]
fn a_mason_builds_another_coffer_where_the_plan_marks_one_and_it_gets_a_paymaster() {
    // D-459: of two blocks, a coffer of the colony's, a branch, with a
    // slot and a lock; the colony cuts a key for it into the pack of the
    // dwarf it appoints its paymaster.
    let mark = r#"(id: "coffer-mark", at: (19, 15), components: {"Mark": {"kind": Int(14), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(COFFER)
        .work_add(mark);
    let keyed = |world: &World| {
        let built = values(world, "Coffer")
            .into_iter()
            .find(|(_, coffer)| coffer[0] == 1);
        built.and_then(|(coffer, _)| {
            let opens = values(world, "Opens");
            let key = opens.iter().find(|(_, opens)| opens[0] == coffer)?.0;
            Some((coffer, key))
        })
    };
    let (world, built) = scene.play_until(2500, |world| keyed(world).is_some());
    assert!(built, "built, and a key cut for it");
    let (coffer, key) = keyed(&world).unwrap();
    assert_eq!(value(&world, "Tile", coffer).unwrap()[..2], [19, 15]);
    assert_eq!(
        value(&world, "Stack", coffer).unwrap()[0],
        kind_number("stone-coffer")
    );
    assert_eq!(
        value(&world, "Lock", coffer).unwrap()[2],
        1,
        "a slot to pay in through"
    );
    // The key is in a dwarf's pack: its paymaster's.
    let pack = value(&world, "Attached", key).unwrap()[0];
    let bearer = value(&world, "Attached", pack).unwrap()[0];
    assert!(
        value(&world, "Mind", bearer).is_some(),
        "carried by a dwarf"
    );
}

#[test]
fn a_mason_builds_a_hospital_bed_where_the_plan_marks_one() {
    // D-428: as a bed, of two blocks, with room for its stock.
    let mark = r#"(id: "ward-mark", at: (19, 15), components: {"Mark": {"kind": Int(13), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let (world, built) = scene.play_until(2000, |world| !values(world, "Hospital").is_empty());
    assert!(built);
    let ward = values(&world, "Hospital")[0].0;
    assert_eq!(value(&world, "Tile", ward).unwrap()[..2], [19, 15]);
    assert!(value(&world, "Bed", ward).is_some(), "a bed");
    assert_eq!(
        value(&world, "Container", ward).unwrap()[0],
        4,
        "room for its stock"
    );
    // Built, its mark is done with and rubbed out.
    let (_, done) = scene.play_until(6000, |world| {
        !values(world, "Hospital").is_empty()
            && values(world, "Mark").iter().all(|(_, mark)| mark[0] != 13)
    });
    assert!(done, "the mark rubbed out");
}

#[test]
fn a_mason_builds_a_wall_where_the_plan_marks_one() {
    // An architect and a mason in a hall, blocks in the mason's store,
    // a wall marked on open floor, below the workshops' bays: in one,
    // nothing else is built (D-405).
    let mark = r#"(id: "wall-mark", at: (19, 15), components: {"Mark": {"kind": Int(6), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let (world, built) = scene.play_until(2000, |world| !values(world, "Wall").is_empty());
    assert!(built);
    let wall = values(&world, "Wall")[0].0;
    assert_eq!(value(&world, "Tile", wall).unwrap()[..2], [19, 15]);
    // From straight beside it, not from across a corner (D-669).
    let walkers = values(&world, "Walker");
    let apart = walkers
        .iter()
        .map(|(_, at)| (at[0].abs_diff(19), at[1].abs_diff(15)));
    let by: Vec<(u32, u32)> = apart.filter(|at| at.0.max(at.1) <= 1).collect();
    assert!(by.iter().any(|at| at.0 + at.1 == 1), "{by:?}");
}

#[test]
fn a_mason_clears_a_walls_site_of_what_lies_on_it_before_it_builds() {
    // D-348: as above, a stone lying where the wall is marked. The mason
    // takes it up and sets it down off the site before the wall stands
    // there: no wall is raised over a thing.
    let mark = r#"(id: "wall-mark", at: (19, 15), components: {"Mark": {"kind": Int(6), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let stone = format!(
        r#"(id: "litter", at: (19, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone")
    );
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark)
        .work_add(&stone);
    let (world, built) = scene.play_until(3000, |world| !values(world, "Wall").is_empty());
    assert!(built);
    // Wherever it is now, in a hand or set down, not where the wall is.
    let tile = value(&world, "Tile", scene.slot("litter")).unwrap();
    assert_ne!(tile[..2], [19, 15], "not under the wall");
}

#[test]
fn a_site_is_cleared_before_the_blocks_lying_by_it_are_taken_up() {
    // D-576: a goblet on the wall's site, and its block lying right beside it.
    // Before, the mason set the block down to clear the site, took it up to
    // build, and so on for good.
    let scene = Scene::new("plan-pair")
        .work_add(&marked("wall-mark", 6, (19, 15)))
        .work_add(&left_at("litter", "gold-goblet", (19, 15)))
        .work_add(&left_at("block", "stone-block", (18, 14)));
    let (world, built) = scene.play_until(3000, |world| !values(world, "Wall").is_empty());
    assert!(built);
    let tile = value(&world, "Tile", scene.slot("litter")).unwrap();
    assert_ne!(tile[..2], [19, 15]);
}

#[test]
fn a_rooms_door_is_built_with_its_walls_before_the_next_rooms_walls() {
    // A wall and the door of one room marked, then a wall of the next,
    // and three blocks in the mason's store: enough for the first room's
    // wall and door, or for the two walls (D-177).
    let mark = |id: &str, kind: u32, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 15), components: {{"Mark": {{"kind": Int({kind}), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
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
    let mark = r#"(id: "door-a", at: (19, 15), components: {"Mark": {"kind": Int(5), "what": Int(3)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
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
    let mark = r#"(id: "wall-mark", at: (19, 15), components: {"Mark": {"kind": Int(6), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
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
        &asleep.replacen("at: (19, 12)", "at: (20, 15)", 1),
        1,
    ));
    // Built at once with the architect by its bed; beside the mark, only
    // once it has woken and gone.
    let sleeper = scene.slot("dwarf-0");
    let built = |scene: &Scene| {
        let (world, built) = scene.play_until(2000, |world| !values(world, "Wall").is_empty());
        assert!(built);
        let walker = value(&world, "Walker", sleeper).unwrap();
        (walker[0] as i32 - 19).abs() > 1 || (walker[1] as i32 - 15).abs() > 1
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

/// Whether a stack of the kind `kind` lies at (19, 14).
fn lies_there(world: &World, kind: u32) -> bool {
    lies_at(world, kind, [19, 14])
}

/// Whether a stack of the kind `kind` lies at `at`.
fn lies_at(world: &World, kind: u32, at: [u32; 2]) -> bool {
    values(world, "Stack").iter().any(|&(slot, ref stack)| {
        stack[0] == kind && value(world, "Tile", slot).is_some_and(|tile| tile[..2] == at)
    })
}

#[test]
fn a_mason_lays_a_floor_of_stone_where_the_plan_marks_one() {
    // D-333: an architect and a mason in a hall, blocks in the mason's
    // store, a floor marked on open floor: a slab of stone laid there.
    let mark = r#"(id: "floor-mark", at: (19, 14), components: {"Mark": {"kind": Int(10), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(mark);
    let floor = kind_number("stone-floor");
    let (world, laid) = scene.play_until(2000, |world| lies_there(world, floor));
    assert!(laid);
    // Its mark rubbed out once laid; the architect, drafting more since
    // D-446, may mark another floor elsewhere.
    let (_, rubbed) = scene.play_until(2200, |world| {
        lies_there(world, floor)
            && values(world, "Mark").iter().all(|&(slot, ref mark)| {
                mark[0] != 10 || value(world, "Tile", slot).is_none_or(|tile| tile[..2] != [19, 14])
            })
    });
    assert!(rubbed, "{:?}", values(&world, "Mark"));
}

#[test]
fn a_wall_marked_to_take_apart_is_taken_apart_and_its_block_laid_down() {
    // D-335: a wall built on open floor in the architect's and mason's
    // hall, marked to take apart: taken apart, its block laid down.
    let walled = Scene::new("walled");
    let wall = walled
        .line("wall-0")
        .replacen("id: \"wall-0\"", "id: \"wall-built\"", 1)
        .replacen("at: (16, 12)", "at: (19, 14)", 1);
    let mark = r#"(id: "raze-mark", at: (19, 14), components: {"Mark": {"kind": Int(11), "what": Int(6)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("plan-pair").work_add(&wall).work_add(mark);
    assert_eq!(values(&scene.play(1), "Wall").len(), 1);
    let block = kind_number("stone-block");
    // Its tile in a workshop's bay, the block is carried off it, beside
    // (D-419): lying loose near where the wall stood.
    let near = |world: &World| {
        values(world, "Stack").into_iter().any(|(slot, stack)| {
            stack[0] == block
                && value(world, "Attached", slot).is_some_and(|link| link[2] == LOOSE)
                && value(world, "Tile", slot).is_some_and(|tile| {
                    tile[0].cast_signed().abs_diff(19) <= 3
                        && tile[1].cast_signed().abs_diff(14) <= 3
                })
        })
    };
    let (_, gone) = scene.play_until(3000, |world| {
        values(world, "Wall").is_empty() && near(world)
    });
    assert!(gone);
}

#[test]
fn a_door_a_bed_and_a_floor_marked_to_take_apart_are_taken_apart() {
    // D-335: in the architect's and mason's hall, a door, a bed and a
    // floor of stone built, each marked to take apart.
    let walled = Scene::new("walled");
    let pair = Scene::new("plan-pair").ladder();
    let moved = |line: &str, from: &str, id: &str, at: &str| {
        let old = line
            .split("at: (")
            .nth(1)
            .unwrap()
            .split(')')
            .next()
            .unwrap();
        line.replacen(&format!("id: \"{from}\""), &format!("id: \"{id}\""), 1)
            .replacen(&format!("at: ({old})"), &format!("at: ({at})"), 1)
    };
    let door = moved(walled.line("door-0"), "door-0", "door-built", "21, 14");
    let bed = moved(pair.line("bed-0"), "bed-0", "bed-built", "23, 14");
    let floor = moved(walled.line("wall-0"), "wall-0", "floor-built", "25, 14")
        .replacen(
            &format!("\"kind\": Int({})", kind_number("stone-wall")),
            &format!("\"kind\": Int({})", kind_number("stone-floor")),
            1,
        )
        .replacen("\"Wall\": {}, \"Solid\": {}, ", "", 1);
    let raze = |id: &str, what: u32, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 14), components: {{"Mark": {{"kind": Int(11), "what": Int({what})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    // Between two walls, that it hangs (D-507).
    let north = moved(walled.line("wall-0"), "wall-0", "wall-n", "21, 13");
    let south = moved(walled.line("wall-0"), "wall-0", "wall-s", "21, 15");
    let scene = pair
        .work_add(&north)
        .work_add(&south)
        .work_add(&door)
        .work_add(&bed)
        .work_add(&floor)
        .work_add(&raze("raze-door", 5, 21))
        .work_add(&raze("raze-bed", 1, 23))
        .work_add(&raze("raze-floor", 10, 25));
    let at = |world: &World, component: &str, x: u32| {
        values(world, component)
            .iter()
            .any(|&(slot, _)| value(world, "Tile", slot).is_some_and(|tile| tile[..2] == [x, 14]))
    };
    let floor_kind = kind_number("stone-floor");
    let start = scene.play(1);
    assert!(at(&start, "Door", 21) && at(&start, "Bed", 23));
    assert!(
        values(&start, "Stack")
            .iter()
            .any(|(_, stack)| stack[0] == floor_kind)
    );
    let (world, gone) = scene.play_until(8000, |world| {
        !at(world, "Door", 21)
            && !at(world, "Bed", 23)
            && !values(world, "Stack")
                .iter()
                .any(|(_, stack)| stack[0] == floor_kind)
    });
    assert!(gone);
    // Their marks rubbed out once done.
    let after = scene.play(world.tick() + 30);
    assert!(values(&after, "Mark").iter().all(|(_, mark)| mark[0] != 11));
}

#[test]
fn a_room_nobody_uses_is_not_taken_apart_while_nothing_needs_its_blocks() {
    // D-335: the room walled on open floor, nobody in it, the plan looking
    // with its architect weighing: its blocks are not worth taking it
    // apart for.
    // A bed and a floor of stone in it.
    let walled = Scene::new("walled");
    let bed = Scene::new("plan-pair")
        .line("bed-0")
        .replacen("id: \"bed-0\"", "id: \"bed-in\"", 1)
        .replacen("at: (28, 12)", "at: (18, 14)", 1);
    let floor = walled
        .line("wall-0")
        .replacen("id: \"wall-0\"", "id: \"floor-in\"", 1)
        .replacen("at: (16, 12)", "at: (17, 14)", 1)
        .replacen(
            &format!("\"kind\": Int({})", kind_number("stone-wall")),
            &format!("\"kind\": Int({})", kind_number("stone-floor")),
            1,
        )
        .replacen("\"Wall\": {}, \"Solid\": {}, ", "", 1);
    let scene = walled.clone().work_add(&bed).work_add(&floor);
    assert_eq!(rooms_in(&scene.play_with(1, &["plan", "society"])).len(), 1);
    let world = scene.play_composed(41, |composition: &str| {
        composition.replace("\"look_slowly\": 600", "\"look_slowly\": 20")
    });
    assert!(values(&world, "Mark").iter().all(|(_, mark)| mark[0] != 11));
}

#[test]
fn a_dwarf_walled_in_from_water_breaks_out() {
    // D-385: a mason walled in a cell of stone in the architect's hall,
    // thirsty past hardship, its waterskin empty, the pool across the
    // hall. The plan marks a wall of its cell to take apart, the way out
    // to the water, and it is taken apart. Before, a dwarf shut in
    // starved there.
    let scene = Scene::new("shut-in");
    let walls = values(&scene.play(0), "Wall").len();
    let (_, out) = scene.play_until(4000, |world| values(world, "Wall").len() < walls);
    assert!(out, "no wall taken apart");
}

#[test]
fn a_dwarf_shut_in_from_water_puts_down_what_weighs_it_and_keeps_its_pick() {
    // D-386: as above, four stones in the walled-in mason's pack: shut in
    // from water it puts them down, to last the longer, and keeps its
    // pick. Before, it bore all it carried.
    let scene = Scene::new("shut-in").work_stack("stones", "stone", 4, "backpack-1");
    let stones = scene.slot("stones");
    let (world, put_down) = scene.play_until(600, |world| {
        value(world, "Attached", stones).is_some_and(|link| link[2] == LOOSE)
    });
    assert!(put_down, "the stones still carried");
    let pick = value(&world, "Attached", scene.slot("pick-1")).unwrap();
    assert_ne!(pick[2], LOOSE, "its pick put down");
}

/// A mark of the plan's of `kind` at (`x`, 15), in the hall of `plan-pair`.
pub(super) fn marked(id: &str, kind: u32, (x, y): (i32, i32)) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int({kind}), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
    )
}

/// One of `kind` lying loose there.
pub(super) fn left_at(id: &str, kind: &str, (x, y): (i32, i32)) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number(kind)
    )
}

/// A kind of thing the scene has none of, as heavy as `weight`.
fn heavy(kind: &str, weight: u32) -> String {
    format!(
        r#"(id: "kind-heavy", components: {{"Kind": {{"number": Int({}), "weight": Int({weight}), "stacks": Bool(false), "hands": Int(1)}}}}),"#,
        kind_number(kind)
    )
}

#[test]
fn rock_dug_out_leaves_no_smooth_face_behind_to_keep_a_door_from_its_place() {
    // D-496: the smooth face of rock since dug out, lying where a door is
    // to stand: it goes with the rock. Before, it lay there for good, and
    // the door's mason stood by it, all but done, without end.
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(&marked("door-a", 5, (19, 15)))
        .work_add(&left_at("face", "smoothed-wall", (19, 15)));
    let (world, built) = scene.play_until(3000, |world| !values(world, "Door").is_empty());
    assert!(built);
    assert!(!lies_at(&world, kind_number("smoothed-wall"), [19, 15]));
    // One on rock still there stays.
    let kept = Scene::new("plan-pair").work_add(&left_at("face", "smoothed-wall", (22, 11)));
    assert!(lies_at(
        &kept.play(5),
        kind_number("smoothed-wall"),
        [22, 11]
    ));
}

#[test]
fn a_mason_with_no_pack_clears_the_site_of_what_lies_there() {
    // D-709: the blocks for a wall in its hand, as it has no pack, and a stone where
    // that is to stand. Before, it stood there with them, all but done, without end:
    // it would put them in its pack before anything else.
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(&marked("wall-a", 6, (19, 15)))
        .work_add(&left_at("stone", "stone", (19, 15)));
    let scene = ["backpack-0", "backpack-1"]
        .into_iter()
        .fold(scene, |scene, pack| {
            // What was in it lies about.
            let inside = format!(r#""to": Signal(Entity("{pack}")), "how": Int({INSIDE})"#);
            let loose = format!(r#""to": Signal(None), "how": Int({LOOSE})"#);
            Scene(scene.without(pack).0.replace(&inside, &loose))
        });
    let (world, built) = scene.play_until(1200, |world| !values(world, "Wall").is_empty());
    assert!(built);
    assert!(!lies_at(&world, kind_number("stone"), [19, 15]));
}

#[test]
fn what_was_to_stand_in_the_bay_of_a_workshop_built_since_is_withdrawn() {
    // D-496: a torch marked in the bay of the mason's bench, where it may
    // never stand (D-405): the plan rubs the mark out. Before, a mason
    // built at it without end.
    let torch = |at| {
        Scene::new("plan-pair")
            .work_stack("blocks", "stone-block", 3, "workshop-2")
            .work_add(&marked("torch-mark", 12, at))
    };
    let marks = |world: &World| values(world, "Mark").iter().any(|(_, mark)| mark[0] == 12);
    let (world, gone) = torch((18, 14)).play_until(1500, |world| !marks(world));
    assert!(gone, "withdrawn");
    assert!(values(&world, "Torch").is_empty(), "and never built");
}

#[test]
fn a_mason_too_laden_to_clear_its_site_lightens_its_pack_first() {
    // D-496: a log lies where a wall is marked, and the mason bears so
    // much it cannot lift it. Before, it stood at the wall, all but done,
    // for good.
    // Nor does what its hands cannot take out of its pack, three stools in
    // one, keep it from the rest.
    let built = |ballast: &str, count: u32| {
        let scene = Scene::new("plan-pair")
            .work_stack("blocks", "stone-block", 3, "workshop-2")
            .work_stack("ballast", ballast, count, "backpack-1")
            .work_add(&marked("wall-mark", 6, (19, 15)))
            .work_add(&heavy("log", 6000))
            .work_add(&left_at("litter", "log", (19, 15)));
        let (world, built) = scene.play_until(3000, |world| !values(world, "Wall").is_empty());
        (built, world.tick())
    };
    let laden = built("ore", 6);
    assert!(laden.0 && laden.1 < 500, "{laden:?}");
    let stools = built("stool", 3);
    assert!(stools.0, "{stools:?}");
}

#[test]
fn a_mason_at_a_site_it_cannot_finish_gives_it_up_for_a_while() {
    // D-496: a thing nobody can lift lies where a wall is marked. The
    // mason works the wall to its last stroke, waits a while, and sets the
    // place aside for other work (D-298). Before, standing there was
    // headway, and it stood for good. It stands straight beside it (D-669).
    let scene = Scene::new("plan-pair")
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_add(&marked("wall-mark", 6, (19, 15)))
        .work_add(&heavy("stone-wall", 40000))
        .work_add(&left_at("litter", "stone-wall", (19, 15)));
    let mason = scene.slot("dwarf-1");
    let (world, set_aside) = scene.play_until(3000, |world| {
        value(world, "Mind", mason).is_some_and(|mind| mind[14..17] == [19, 14, 0])
    });
    assert!(set_aside);
    assert!(values(&world, "Wall").is_empty());
}

#[test]
fn a_door_with_a_wall_on_one_side_alone_comes_loose() {
    // D-507: in the hall's west wall it hangs in the rock; out on the floor
    // with one wall beside it, it falls, a stone door lying there; and with
    // a wall marked to be built on its other side, it stays.
    let walled = Scene::new("walled");
    let put = |from: &str, id: &str, (x, y): (i32, i32)| {
        let line = walled.line(from);
        let old = line.split("at: (").nth(1).unwrap();
        let old = old.split(')').next().unwrap().to_string();
        line.replacen(&format!("id: \"{from}\""), &format!("id: \"{id}\""), 1)
            .replacen(&format!("at: ({old})"), &format!("at: ({x}, {y})"), 1)
    };
    let hall = Scene::new("plan-pair")
        .work_add(&put("wall-0", "wall-n", (22, 13)))
        .work_add(&put("door-0", "door-x", (22, 14)));
    let doors = |scene: &Scene| values(&scene.play(3), "Door").len();
    assert_eq!(doors(&hall), 0);
    assert!(lies_at(&hall.play(3), kind_number("stone-door"), [22, 14]));
    let to_build = hall.clone().work_add(&marked("wall-mark", 6, (22, 15)));
    assert_eq!(doors(&to_build), 1);
    let both = hall.work_add(&put("wall-0", "wall-s", (22, 15)));
    assert_eq!(doors(&both), 1);
}
