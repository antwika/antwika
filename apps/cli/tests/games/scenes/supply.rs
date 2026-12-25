//! Supplies by the miners at work below (D-235, D-236).

use super::*;

/// Where the supply's stair down is, and the supply on the level below.
const STAIR: (i32, i32) = (18, 13);
const SUPPLY: (i32, i32) = (23, 13);

impl Scene {
    /// The supply scene with a stair down at [`STAIR`] to a passage along
    /// row 13 of level 1, the four miners on it, at (17, 12) to (20, 12)
    /// dug out above it, and a supply of the plan marked at [`SUPPLY`].
    fn supply_below(self) -> Self {
        let (x, y) = SUPPLY;
        (1..=4)
            .fold(
                self.work_dig(1, |(x, y)| {
                    (y == 13 && (17..=24).contains(&x)) || (y == 12 && (17..=20).contains(&x))
                }),
                |scene, miner| scene.work_on_level(&format!("dwarf-{miner}"), 1),
            )
            .work_stair(STAIR)
            .work_add(&format!(
                r#"(id: "supply", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(7), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
            ))
    }

    /// The scene with a cask, `id`, holding `water`, in the carpenter's
    /// bench's store, or else lying at `at` on level `z`.
    fn supply_cask(self, id: &str, water: u32, place: Result<(), (i32, i32, i32)>) -> Self {
        let (at, link) = match place {
            Ok(()) => (
                String::new(),
                format!(
                    r#""Attached": {{"to": Signal(Entity("workshop-12")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}"#
                ),
            ),
            Err((x, y, z)) => (
                format!("at: ({x}, {y}), "),
                format!(
                    r#""Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}"#
                ),
            ),
        };
        self.work_add(&format!(
            r#"(id: "{id}", {at}components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Water": {{"amount": Int({water}), "most": Int(6000)}}, "Drink": {{"from": Signal(None)}}, {link}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("water-cask")
        ))
    }
}

/// Where the thing `slot` lies, if it lies loose, and its water.
fn lying_at(world: &World, slot: u32) -> Option<((i32, i32, i32), u32)> {
    let link = value(world, "Attached", slot)?;
    let tile = value(world, "Tile", slot)?;
    let water = value(world, "Water", slot).map_or(0, |water| water[0]);
    (link[2] == LOOSE).then(|| {
        (
            (
                tile[0].cast_signed(),
                tile[1].cast_signed(),
                tile[2].cast_signed(),
            ),
            water,
        )
    })
}

#[test]
fn a_dwarf_fills_a_cask_from_the_store_at_a_pool_and_sets_it_down_at_the_supply_below() {
    // A carpenter that cares for others by its bench, an empty cask in
    // the bench's store, a pool beside it; a stair down to a passage
    // where a miner works, and the supply marked there. It takes the
    // cask, fills it at the pool, carries it down and sets it at the
    // supply (D-235), where the miner drinks from it rather than climb.
    let scene = Scene::new("supply")
        .supply_below()
        .supply_cask("cask", 0, Ok(()));
    let cask = scene.slot("cask");
    let (x, y) = SUPPLY;
    let (world, stocked) = scene.play_until(1500, |world| {
        lying_at(world, cask).is_some_and(|(at, _)| at == (x, y, 1))
    });
    assert!(stocked, "the cask lies at the supply");
    let (_, water) = lying_at(&world, cask).unwrap();
    assert!(water >= 1000, "filled at the pool: {water}");
}

#[test]
fn a_miner_below_drinks_from_a_cask_at_its_supply_rather_than_climb() {
    // The miner on level 1, its body a quarter watered and its skin dry,
    // a full cask lying at the supply on its level, the pool a climb
    // above. It drinks from the cask (D-235), as from a pool, and never
    // climbs. Before, a cask was nothing to drink from.
    let scene = Scene::new("supply")
        .supply_below()
        .with("dwarf-1", "Water", "amount", "Int(600)")
        .with("waterskin-1", "Water", "amount", "Int(0)")
        .supply_cask("cask", 6000, Err((SUPPLY.0, SUPPLY.1, 1)));
    let (miner, cask) = (scene.slot("dwarf-1"), scene.slot("cask"));
    let (world, drunk) = scene.play_until(400, |world| {
        value(world, "Water", miner).is_some_and(|water| water[0] >= 1500)
    });
    assert!(drunk, "it drank");
    assert_eq!(
        value(&world, "Walker", miner).unwrap()[6],
        1,
        "on its level"
    );
    assert!(lying_at(&world, cask).unwrap().1 < 6000, "from the cask");
}

#[test]
fn a_dish_in_a_store_is_carried_down_to_the_supply() {
    // A roast in the bench's store, the supply below with none: the
    // carpenter carries it down and sets it there (D-235), for the miner
    // to eat rather than climb.
    let scene =
        Scene::new("supply")
            .supply_below()
            .work_food("roast", "roast", 1200, "workshop-12");
    let roast = scene.slot("roast");
    let (x, y) = SUPPLY;
    let (_, stocked) = scene.play_until(900, |world| {
        lying_at(world, roast).is_some_and(|(at, _)| at == (x, y, 1))
    });
    assert!(stocked, "the roast lies at the supply");
}

#[test]
fn a_supply_where_only_children_are_is_not_stocked() {
    // As above, but the four below are children, who do not work (D-145):
    // nobody there for the supply to be stocked for.
    let mut scene =
        Scene::new("supply")
            .supply_below()
            .work_food("roast", "roast", 1200, "workshop-12");
    for child in 1..=4 {
        let line = scene.line(&format!("dwarf-{child}")).to_string();
        let young = line.replacen(
            "\"Walker\":",
            "\"Youth\": {\"until\": Int(36000)}, \"Walker\":",
            1,
        );
        scene = Scene(scene.0.replacen(&line, &young, 1));
    }
    let roast = scene.slot("roast");
    let (x, y) = SUPPLY;
    let (_, stocked) = scene.play_until(900, |world| {
        lying_at(world, roast).is_some_and(|(at, _)| at == (x, y, 1))
    });
    assert!(!stocked, "the roast is left in its store");
}

#[test]
fn a_miner_deep_below_by_a_cask_that_holds_what_it_would_drink_mines_on() {
    // The miner on level 13, keen to work, its water under half: 1,600 of
    // the 3,600 its body and skin hold. A cask lies three tiles off on its
    // level. Below half, a miner weighs the climb back besides (D-211),
    // 520 here, and so drinks at once from water near; by a cask holding
    // the 2,000 it would drink, it need not, and mines on (D-236). By one
    // holding less, it drinks what there is now.
    let scene = Scene::new("supply")
        .work_level(1, 13, false)
        .work_dig(13, |(x, y)| {
            (y == 13 && (17..=24).contains(&x)) || (x, y) == (17, 12)
        })
        .work_on_level("dwarf-1", 13)
        .with("dwarf-1", "Temper", "work", "Int(400)")
        .with("dwarf-1", "Water", "amount", "Int(1200)")
        .with("waterskin-1", "Water", "amount", "Int(400)");
    let task = |water: u32| {
        let scene = scene.clone().supply_cask("cask", water, Err((20, 13, 13)));
        let world = scene.play(2);
        value(&world, "Mind", scene.slot("dwarf-1")).unwrap()[0]
    };
    assert_eq!(task(6000), word("tasks", "mine"), "by a stocked cask");
    assert_eq!(task(1000), word("tasks", "drink"), "by one short of it");
}

#[test]
fn a_thirsty_miner_below_drinks_at_water_a_level_away_where_the_stairs_lead() {
    // A thirsty miner on level 2, stairs up to level 1 and the surface's
    // pool; a full cask on level 1, by the stairs: it drinks there, a
    // level up, not two (D-249). The cask in a cave on level 1 walled off
    // from the stairs: it goes up to the pool. Before, a dwarf looked for
    // water only on its own level and the surface.
    let scene = Scene::new("supply")
        .work_level(1, 2, true)
        .work_dig(1, |(x, y)| {
            y == 13 && ((17..=20).contains(&x) || (22..=24).contains(&x))
        })
        .work_dig(2, |(x, y)| (12..=13).contains(&y) && (17..=20).contains(&x))
        .work_stair(STAIR)
        .work_add(r#"(id: "stair-on", at: (20, 13), components: {"Stair": {}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}, "Position": {"x": X(0), "y": Y(0)}}),"#)
        .work_on_level("dwarf-1", 2)
        .with("dwarf-1", "Water", "amount", "Int(600)")
        .with("waterskin-1", "Water", "amount", "Int(0)");
    // The level of the water it goes to.
    let goes_to = |x: i32| {
        let scene = scene.clone().supply_cask("cask", 6000, Err((x, 13, 1)));
        let world = scene.play(3);
        let dwarf = scene.slot("dwarf-1");
        let task = value(&world, "Mind", dwarf).unwrap()[0];
        assert_eq!(task, word("tasks", "drink"));
        value(&world, "Destination", dwarf).unwrap()[3]
    };
    assert_eq!(goes_to(17), 1, "the cask by the stairs");
    assert_eq!(goes_to(23), 0, "the pool, the cask walled off");
    // And it drinks there.
    let scene = scene.supply_cask("cask", 6000, Err((17, 13, 1)));
    let cask = scene.slot("cask");
    let (_, drunk) = scene.play_until(300, |world| {
        lying_at(world, cask).is_some_and(|(_, water)| water < 6000)
    });
    assert!(drunk, "from the cask");
}

#[test]
fn a_mason_that_cares_hollows_a_jar_for_a_supply_that_lacks_one_before_blocks() {
    // A mason that cares for others by its bench, six stones in its pack.
    // With the four miners below and their supply holding no cask, it
    // hollows a jar of two stones first (D-235), weighing what a cask
    // would spare them; with no supply, it squares its stones into
    // blocks, the first of the bench's recipes. The colony's fungus
    // stalks lay unhauled in iteration 13's first run, so no cask of
    // staves was made; stone lies everywhere.
    let mason = |scene: Scene| {
        scene
            .with(
                "dwarf-0",
                "Role",
                "held",
                &format!("Int({})", 1 << word("roles", "mason")),
            )
            .work_stack("stones", "stone", 6, "backpack-0")
    };
    // Before a second is done, that another began as the first was still
    // on its way down, and sees through (D-482).
    let jars = |scene: &Scene| work::work_count(&scene.play(300), "stone-jar").0;
    assert_eq!(jars(&mason(Scene::new("supply").supply_below())), 1);
    assert_eq!(jars(&mason(Scene::new("supply"))), 0);
}

#[test]
fn a_dwarf_stocking_a_supply_no_longer_marked_gives_its_errand_up() {
    // The carpenter at the errand of stocking a supply that is no longer
    // marked, withdrawn as the miners moved on (D-235): it stops, its
    // errand done, and is free to choose again.
    let scene = Scene::new("supply");
    let line = scene.line("dwarf-0").to_string();
    let stocking = line.replacen(
        r#""Mind": {"#,
        &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "stock")),
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &stocking, 1));
    let world = scene.play_with(1, &["tasks"]);
    assert_eq!(
        value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[0],
        word("tasks", "mine")
    );
}

#[test]
fn blocks_a_site_below_asks_for_are_carried_down_and_set_beside_it() {
    // The supply scene's passage below, a kitchen's site marked on it,
    // and the blocks in the mason's store above: the site asks for
    // them, and they are carried down and set down beside it (D-320),
    // not left in the store a climb away from every builder.
    let (x, y) = (22, 13);
    let scene = Scene::new("supply")
        .supply_below()
        .work_add(&format!(
            r#"(id: "kitchen-site", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(2), "what": Int(17)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ));
    // By 4,800 ticks: the architect weighs a kind of option more each
    // round since D-421, a room's floor, and comes to the site later.
    let world = scene.play(4800);
    let block = kind_number("stone-block");
    let beside: u32 = values(&world, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == block)
        .filter_map(|(slot, stack)| {
            let ((sx, sy, sz), _) = lying_at(&world, slot)?;
            (sz == 1 && sx.abs_diff(x).max(sy.abs_diff(y)) <= 2).then_some(stack[1])
        })
        .sum();
    // The kitchen's three blocks (D-427): before, a fourth, a stray, lay
    // there too as the dwarves happened to walk, and was counted.
    assert!(beside >= 3, "{beside} blocks beside the site");
}
