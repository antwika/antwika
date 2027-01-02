//! Roles and the colony's plan (D-124, D-125).

use super::*;

/// The workshops there are, by number, and the beds built.
fn plan_built(world: &World) -> (Vec<u32>, usize) {
    let mut shops: Vec<u32> = values(world, "Workshop")
        .iter()
        .map(|(_, w)| w[0])
        .collect();
    shops.sort_unstable();
    let beds = values(world, "Bed")
        .iter()
        .filter(|(slot, _)| value(world, "Tile", *slot).is_some())
        .count();
    (shops, beds)
}

/// The ore left on the cave's level, and the tiles mined.
fn plan_dug(world: &World) -> (u32, u32) {
    let ore = values(world, "Lode")
        .iter()
        .filter(|(_, lode)| lode[2] == 0)
        .map(|(_, lode)| lode[3..19].iter().map(|row| row.count_ones()).sum::<u32>())
        .sum();
    (ore, values(world, "Colony")[0].1[0])
}

#[test]
fn work_that_suits_a_dwarfs_role_it_does_first() {
    // A dwarf by the forge, anvil and mason's bench, with two steel bars
    // and a stone in its pack: makings for either.
    let scene = Scene::new("work-mason")
        .work_stack("bars", "steel-bar", 2, "backpack-0")
        .work_stack("stone", "stone", 1, "backpack-0");
    let made = |role: &str| {
        let world = scene
            .clone()
            .with(
                "dwarf-0",
                "Role",
                "held",
                &format!("Int({})", 1 << word("roles", role)),
            )
            .play(220);
        let count = |kind: u32| {
            values(&world, "Stack")
                .iter()
                .filter(|(_, stack)| stack[0] == kind)
                .map(|(_, stack)| stack[1])
                .sum::<u32>()
        };
        (
            count(kind_number("steel-pick")),
            count(kind_number("stone-block")),
        )
    };
    // A: a mason: it dresses the stone first.
    assert_eq!(made("mason"), (0, 1));
    // B: a smith: it makes the bars into a steel pick first.
    assert_eq!(made("smith"), (1, 0));
}

#[test]
fn only_an_architect_draws_the_plan_and_with_one_miners_dig_what_it_marks() {
    // A dwarf in a small hall, a vein of ore two tiles into the rock.
    let scene = Scene::new("plan-hall").ladder();
    let planned = |scene: &Scene| {
        let early = scene.play(300);
        (
            !values(&early, "Mark").is_empty(),
            plan_dug(&scene.play(1500)),
        )
    };
    // A: an architect: it marks a corridor to the ore and digs toward
    // it, and a bedroom for itself (D-168); the gold it strikes the
    // colony's, it crafts to sell between, and it sees to the stone each
    // tile leaves (D-193).
    // 5 tiles since its distaste for nature's food fades as it hungers
    // (D-327); 4 since one asleep by the loud benches rests the less
    // (D-502); 5 since its pick goes in its pack, not on the floor, while
    // its hands are busy (D-516); 4 since it goes straight, by other tiles (D-670).
    assert_eq!(planned(&scene), (true, (2, 4)));
    // B: a miner: no plan; it digs the rock nearest, and not to the ore.
    let miner = scene.clone().with(
        "dwarf-0",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", "miner")),
    );
    // 11 since a mushroom eaten raw lowers its mood (D-321); 10 since it
    // eats and drinks its fill once it does (D-482).
    assert_eq!(planned(&miner), (false, (2, 10)));
}

#[test]
fn the_plan_sites_the_workshops_the_colony_lacks_and_they_are_built_of_blocks() {
    // The architect's hall, the architect housed, so that no bedroom's
    // marks keep blocks from the workshops (D-223), and a well in its
    // corner, so that none is built first (D-322).
    let scene = Scene::new("plan-hall").ladder().housed(1).well_at((28, 16));
    // A: eight blocks in the mason's store: the forge and the anvil,
    // which the colony starts with and the hall lacks, are built first
    // where the plan says (D-297).
    let stocked = scene
        .clone()
        .work_stack("blocks", "stone-block", 8, "workshop-2");
    assert_eq!(plan_built(&stocked.play(1500)).0, vec![0, 1, 2, 6]);
    // B: none: no workshop.
    assert_eq!(plan_built(&scene.play(1500)).0, vec![2, 6]);
}

#[test]
fn a_workshop_busy_all_the_time_gets_another_of_its_kind() {
    // D-407: as above, three blocks in the store, enough for one
    // workshop; the maps remembering the mason's bench worked all the time
    // of late, twenty thousand ticks at its middle. The plan builds another
    // mason's bench before the anvil the colony starts with: more work
    // there than one takes. Without that memory, the anvil.
    let scene = Scene::new("plan-hall")
        .ladder()
        .housed(1)
        .well_at((28, 16))
        .work_stack("blocks", "stone-block", 3, "workshop-2");
    let busy = scene.clone().work_add(
        r#"(id: "worked", components: {"Footfall": {"x": Int(17), "y": Int(13), "z": Int(0), "worked": Int(20000)}}),"#,
    );
    assert_eq!(plan_built(&busy.play(3000)).0, vec![2, 2, 6]);
    assert_eq!(plan_built(&scene.play(3000)).0, vec![1, 2, 6]);
}

#[test]
fn with_its_ore_dug_the_plan_opens_a_way_to_the_level_below_with_ore() {
    // The architect's hall, no ore in reach, over a level of rock; the
    // two blocks a stair takes in the mason's store.
    let scene =
        Scene::new("plan-below")
            .ladder()
            .work_stack("blocks", "stone-block", 2, "workshop-2");
    let stairs = |scene: &Scene| values(&scene.play(1500), "Stair").len();
    // A: ore on the level below: it opens a way down.
    let ore = scene
        .clone()
        .with("lode-1-0-1", "Lode", "row15", "Int(3072)");
    assert_eq!(stairs(&ore), 1);
    // B: none known below: it goes to see, all the same (D-492). Before, it
    // dug rooms by the drafting table, and never went down.
    assert_eq!(stairs(&scene), 1);
}

/// How many things the plan has had built of stone blocks in `world`:
/// its workshops, and the slabs of floor laid. The architect paves a
/// stretch of the frame's lines before a workshop nobody asks for, a
/// slab being worth more for its block (D-460).
fn built_of_blocks(world: &World) -> usize {
    let floor = kind_number("stone-floor");
    let slabs = values(world, "Stack")
        .iter()
        .filter(|(_, stack)| stack[0] == floor)
        .count();
    plan_built(world).0.len() + slabs
}

/// Three stone blocks lying in the pair's hall, and a stockpile's nine
/// tiles marked along its south wall: with none, the colony's first
/// stockpile takes the one square of the architect's frame the hall has
/// free, whole, and no workshop goes there (D-460).
fn loose_blocks() -> String {
    let blocks = format!(
        r#"(id: "loose-blocks", at: (21, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(3)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone-block")
    );
    let pile = |x: i32| {
        format!(
            r#"(id: "pile-{x}", at: ({x}, 16), components: {{"Mark": {{"kind": Int(3), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    (16..25).map(pile).fold(blocks, |all, pile| all + &pile)
}

#[test]
fn a_builder_fetches_blocks_lying_loose_where_no_store_has_any() {
    // An architect and a mason, the mason's bench a forge, so that no
    // store keeps blocks, and three blocks lying in the hall: the plan
    // sites a workshop, and it is built of them (D-172).
    let blocks = loose_blocks();
    // A door each for its two dwarves, so that the colony is not short
    // of rooms, which would come before a workshop nobody asks for
    // (D-192).
    let none = Scene::new("plan-pair")
        .with("workshop-2", "Workshop", "number", "Int(0)")
        .housed(2);
    let scene = none.clone().work_add(&blocks);
    let shops = |scene: &Scene| built_of_blocks(&scene.play(1300));
    // One thing of them, or more: a workshop, or a stretch of paving
    // (D-460); the mason's bench, which the colony lacks and has a
    // blueprint of, built of them makes blocks of its own (D-297).
    assert!(shops(&scene) > shops(&none));
}

#[test]
fn short_of_rooms_the_plan_keeps_its_blocks_from_a_workshop_nobody_asks_for() {
    // The same: an architect and a mason, no store, three blocks lying
    // in the hall, which no dwarf asks aloud for anything to be made of.
    let blocks = loose_blocks();
    let scene = Scene::new("plan-pair")
        .with("workshop-2", "Workshop", "number", "Int(0)")
        .work_add(&blocks);
    let shops = |scene: &Scene| built_of_blocks(&scene.play(1300));
    let before = built_of_blocks(&scene.play(0));
    // A: a door each: housed, it builds of them, a workshop or paving.
    assert!(shops(&scene.clone().housed(2)) > before);
    // B: no rooms: a home for each comes first, and the blocks wait for
    // one (D-192). One of them may pave a tile.
    let stands = |ticks: u64| plan_built(&scene.play(ticks)).0;
    assert_eq!(stands(1300), stands(0));
}

#[test]
fn the_blocks_a_door_marked_takes_are_kept_from_a_workshop_nobody_asks_for() {
    // As above, housed, the three blocks lying in the hall, a workshop's
    // worth. A: a door marked besides, in rock not yet dug: the two
    // blocks it takes are kept for it, and the one left builds nothing
    // (D-223). B: without it, the workshop is built. Before, a door
    // marked counted as a room begun, and a workshop nobody asked for
    // took the blocks it waited for (D-199's trial of bedrooms below).
    let blocks = loose_blocks();
    let scene = Scene::new("plan-pair")
        .with("workshop-2", "Workshop", "number", "Int(0)")
        .work_add(&blocks)
        .housed(2);
    let marked = scene.clone().work_add(
        r#"(id: "door-mark", at: (30, 20), components: {"Mark": {"kind": Int(5), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#,
    );
    let shops = |scene: &Scene| built_of_blocks(&scene.play(1300));
    let before = built_of_blocks(&scene.play(0));
    // No workshop; the one left may pave a tile.
    let stands = |world: &World| plan_built(world).0;
    let kept = stands(&marked.play(1300));
    assert_eq!(kept, stands(&marked.play(0)), "kept for the door");
    assert!(shops(&scene) > before, "built");
}

#[test]
fn two_builders_never_hold_one_site_and_share_the_blocks_in_store() {
    // An architect and a mason by the mason's bench, housed, so that no
    // bedroom's marks keep blocks from the workshops (D-223), and a well
    // in the hall's corner, so that none is built first (D-322).
    let scene = Scene::new("plan-pair").ladder().housed(2).well_at((28, 16));
    let built = |blocks: u32| {
        let scene = scene
            .clone()
            .work_stack("blocks", "stone-block", blocks, "workshop-2");
        plan_built(&scene.play(950)).0
    };
    // Played 950 ticks: the two are done by the 850th, with a breath between
    // their tasks (D-544), and it stays so to the 1,300th.
    // A: three blocks, a workshop's worth: the hearth, built once.
    // (The anvil, which the hall lacks, before the hearth, D-297.)
    assert_eq!(built(3), vec![1, 2, 6]);
    // B: seven, the forge's four and the anvil's three: the two build
    // them side by side. (Six were once enough, a block coming from a
    // room the plan dug for stone with nothing else marked; the doors it
    // is housed by have their rock marked to dig since, D-309.)
    assert_eq!(built(7), vec![0, 1, 2, 6]);
}

#[test]
fn a_loose_stone_is_hauled_to_the_workshop_that_takes_it_or_else_the_stockpile() {
    // An architect and a mason in a hall, a stone lying in it.
    let stone = r#"(id: "stone", at: (21, 13), components: {"Stack": {"kind": Int(6), "count": Int(1)}, "Attached": {"to": Signal(None), "how": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    // Housed, so that no bedroom is dug, whose stones would be hauled
    // too (D-192).
    let scene = Scene::new("plan-pair").housed(2).work_add(stone);
    let hauled = |scene: &Scene| {
        // Long enough for the architect's first sweep of its options, a
        // piece a tick, before it drafts (D-412).
        let world = scene.play(2500);
        let slot = scene.slot("stone");
        // Where the stone lies loose, if it does, and whether on the
        // stockpile.
        let lying = value(&world, "Attached", slot)
            .filter(|link| link[2] == 0)
            // The stone still, not something that has its slot since.
            .filter(|_| value(&world, "Stack", slot).is_some_and(|it| it[0] == 6))
            .and_then(|_| value(&world, "Tile", slot));
        let piled = lying.as_ref().is_some_and(|at| {
            values(&world, "Mark").iter().any(|(mark, kind)| {
                kind[0] == 3 && value(&world, "Tile", *mark).unwrap()[..2] == at[..2]
            })
        });
        (lying.is_some(), piled)
    };
    // A: the mason's bench takes stone: into its store, and dressed.
    assert_eq!(hauled(&scene), (false, false));
    // B: the bench a forge: nothing takes stone, so to the stockpile.
    let forge = scene
        .clone()
        .with("workshop-2", "Workshop", "number", "Int(0)");
    assert_eq!(hauled(&forge), (true, true));
}

#[test]
fn things_of_a_sort_are_packed_in_a_bin_on_its_stockpile() {
    // D-493: a bare tile for any thing and one for stone with a bin on it,
    // of the hall's floor; sandstone and shale lying by: both go into the
    // bin, not one onto the bare tile.
    let thing = |id: &str, kind: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let pile = |id: &str, sort: u32, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(3), "what": Int({sort})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    // The sort of stone, one more than its number, as marks say it.
    let sorts = include_str!("../../../../../packages/games/colony/data/content/sorts.ron");
    let before = sorts.split("(name: \"stone\"").next().unwrap();
    let stone = u32::try_from(before.matches("(name: \"").count()).unwrap() + 1;
    let scene = Scene::new("carry-pair")
        .work_add(&pile("any", 0, (17, 13)))
        .work_add(&pile("stones", stone, (18, 13)))
        .work_add(&thing("bin", "bin", (18, 13)))
        .work_add(&thing("sand", "sandstone", (17, 11)))
        .work_add(&thing("shale", "shale", (17, 12)));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let at = |world: &World, id: &str| {
        let tile = value(world, "Tile", scene.slot(id)).unwrap();
        (tile[0], tile[1])
    };
    let (_, packed) = scene.play_until(1500, |world| {
        at(world, "sand") == (18, 13) && at(world, "shale") == (18, 13)
    });
    assert!(packed, "both in the bin");
}

/// The dwarves of `world` that hold the role numbered `role` (D-152).
fn holding(world: &World, role: &str) -> Vec<u32> {
    let role = word("roles", role);
    values(world, "Role")
        .iter()
        .filter(|(_, held)| held[0] & (1 << role) != 0)
        .map(|(slot, _)| *slot)
        .collect()
}

#[test]
fn the_manager_tells_a_dwarf_to_take_up_a_trade_the_colony_wants_hands_for() {
    // Stone in the mason's store waits to be dressed into blocks, and
    // none of the six is a mason; any may dress it, a mason sooner.
    // As much as its inputs have room for (D-413): 30 before.
    let scene = Scene::new("roles-manager").work_stack("stone", "stone", 25, "workshop-2");
    // A: the manager goes to the miner with fewest roles, the first, and
    // tells it: within seconds it is a mason.
    let world = scene.play(900);
    assert_eq!(holding(&world, "mason"), vec![scene.slot("dwarf-1")]);
    let manager = value(&world, "Role", scene.slot("dwarf-0")).unwrap();
    assert_eq!(manager[4], 0, "its order carried out");
    // B: with no manager, nobody is told, and none is a mason by then;
    // the six dress the stone themselves. Each looks about it on its own
    // once a minute, and the first to takes up managing, as a
    // colony of six wants.
    let alone = scene.clone().with(
        "dwarf-0",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", "miner")),
    );
    assert!(holding(&alone.play(900), "mason").is_empty());
    let later = alone.play(3700);
    // (The last but one since D-413, its stone fewer.)
    assert_eq!(holding(&later, "manager"), vec![scene.slot("dwarf-4")]);
    // (Taken up sooner since D-413, it has told one to be a mason by
    // then, as A's manager does.)
}

#[test]
fn with_its_pool_low_the_plan_has_a_well_built_and_water_led_to_it_from_a_spring() {
    // An architect and a mason, blocks in the mason's store (D-153), and
    // rock below to sink a shaft in (D-503).
    let scene =
        Scene::new("plan-well")
            .ladder()
            .work_stack("blocks", "stone-block", 10, "workshop-2");
    let wells = |scene: &Scene| values(&scene.play(1500), "Lift").len();
    // A: a spring on the level, its water unclean, and no well: one is
    // marked and built, and a valve and pipes with it. No other, though the
    // blocks are there: one well does for the two of them.
    let spring = super::flow::basin("spring", (20, 13), 0, 2000);
    let low = scene.clone().work_add(&spring);
    let world = low.play(1500);
    assert_eq!(values(&world, "Lift").len(), 1);
    let (led, _) = low.play_until(5000, |world| {
        let wells = values(world, "Lift");
        let well = wells
            .first()
            .and_then(|&(slot, _)| value(world, "Water", slot));
        well.is_some_and(|water| water[0] > 0)
    });
    assert!(led.tick() < 5000, "water in it: {:?}", values(&led, "Mark"));
    // B: a well there, clean and full: no other.
    assert_eq!(wells(&low.clean_pools()), 0);
}

#[test]
fn a_full_stockpile_is_given_nine_tiles_more() {
    // Two dwarves by a carpenter's bench, the plan in force, its drafting
    // done, and a stockpile of one tile holding copper ore, which no built
    // workshop takes. Clay lies by them, which none takes either: the
    // stockpile has no tile free for it, and the plan marks nine more
    // (D-275). With the clay on the stockpile's tile instead, none.
    let thing = |id: &str, kind: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let bed = |(x, y): (i32, i32)| {
        format!(
            r#"(id: "bed-{x}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(1), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    let piles = |clay_at: (i32, i32)| {
        let scene = Scene::new("carry-pair")
            .work_add(
                r#"(id: "pile", at: (19, 13), components: {"Mark": {"kind": Int(3), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}}),"#,
            )
            .work_add(&thing("ore", "copper-ore", (19, 13)))
            .work_add(&thing("clay", "clay", clay_at))
            // Their beds' places marked, so that beds come first no more.
            .work_add(&bed((16, 11)))
            .work_add(&bed((19, 11)));
        let planned = r#""Plan": {"active": Bool(true), "progress": Int(100000)}"#;
        let scene = Scene(scene.0.replacen(r#""Plan": {}"#, planned, 1));
        // A whole sweep of the architect's options, a piece a tick
        // (D-412).
        let world = scene.play_with(90, &["plan"]);
        values(&world, "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == 3)
            .count()
    };
    // Five, of the nine it would: the rest of the hall is the workshops'
    // bays (D-292), and none where the clay lies (D-426).
    assert_eq!(piles((17, 11)), 6, "full: five more");
    assert_eq!(piles((19, 13)), 1, "the clay on the ore: not full");
}

#[test]
fn a_workshop_marked_to_take_apart_is_its_store_emptied_first() {
    // The mason's bench marked to be taken apart (D-296), three blocks and
    // a roast in its store: they are carried out, and it is taken apart.
    // Unmarked, it stands.
    let scene = Scene::new("plan-pair")
        .housed(2)
        .work_stack("blocks", "stone-block", 3, "workshop-2")
        .work_food("roast", "roast", 1200, "workshop-2");
    let marked = scene.clone().work_add(
        r#"(id: "apart", at: (17, 13), components: {"Mark": {"kind": Int(9), "what": Int(2)}, "Tile": {"x": X(0), "y": Y(0)}}),"#,
    );
    let stands = |world: &World| {
        values(world, "Workshop")
            .iter()
            .any(|(_, shop)| shop[0] == 2)
    };
    let (world, gone) = marked.play_until(2400, |world| !stands(world));
    assert!(gone, "taken apart");
    // The blocks it held carried out first, not lost with it.
    let blocks = value(&world, "Attached", marked.slot("blocks")).unwrap();
    assert_ne!(blocks[0], marked.slot("workshop-2"), "carried out");
    // And the roast, which no workshop there takes, carried out too.
    let roast = value(&world, "Attached", marked.slot("roast"));
    assert!(
        roast
            .as_ref()
            .is_none_or(|roast| roast[0] != marked.slot("workshop-2")),
        "{roast:?}"
    );
    assert!(stands(&scene.play(600)), "unmarked, it stands");
}

/// `scene` with the blueprint of the workshop `name` given `parts`, each
/// its kind and how many (D-414).
fn with_parts(scene: Scene, name: &str, parts: &[(&str, u32)]) -> Scene {
    let line = scene.line(&format!("blueprint-{name}")).to_string();
    let fields: String = ["part", "part2", "part3"]
        .iter()
        .zip(parts)
        .map(|(field, (kind, count))| {
            format!(
                r#", "{field}": Int({}), "{field}_count": Int({count})"#,
                kind_number(kind)
            )
        })
        .collect();
    let cut = line.replacen("}}),", &format!("{fields}}}}}),"), 1);
    Scene(scene.0.replacen(&line, &cut, 1))
}

#[test]
fn a_workshop_taken_apart_gives_back_its_parts() {
    // D-414: the mason's bench, built of three stone and two picks, taken
    // apart: the stone laid down where it stood, a stack, and the picks,
    // which do not stack, each a thing of its own.
    let scene = with_parts(
        Scene::new("plan-pair").housed(2),
        "mason-bench",
        &[("stone", 3), ("pick", 2)],
    )
    .work_add(
        r#"(id: "apart", at: (17, 13), components: {"Mark": {"kind": Int(9), "what": Int(2)}, "Tile": {"x": X(0), "y": Y(0)}}),"#,
    );
    let stands = |world: &World| {
        values(world, "Workshop")
            .iter()
            .any(|(_, shop)| shop[0] == 2)
    };
    let (world, gone) = scene.play_until(2400, |world| !stands(world));
    assert!(gone, "taken apart");
    let lying = |kind: &str| {
        values(&world, "Stack")
            .into_iter()
            .filter(|(slot, stack)| {
                // Loose, by how it hangs.
                stack[0] == kind_number(kind) && value(&world, "Attached", *slot).unwrap()[2] == 0
            })
            .map(|(_, stack)| stack[1])
            .collect::<Vec<u32>>()
    };
    assert!(lying("stone").contains(&3), "{:?}", lying("stone"));
    assert!(
        lying("pick").iter().filter(|&&count| count == 1).count() >= 2,
        "{:?}",
        lying("pick")
    );
}

#[test]
fn a_workshop_is_built_once_its_parts_lie_beside_its_site_and_takes_only_as_many() {
    // D-414: a hearth's site, its blueprint two steel bars besides its
    // blocks, which no workshop there takes, three beside it and two more:
    // built, two of the first three used, the rest left lying.
    // And a cask, its water spilt as it is built in (D-495): before, the
    // water was gone, and the world stood still at the loss.
    let parts = [("steel-bar", 2), ("water-cask", 1)];
    let cask = loose("cask", "water-cask", 1, (22, 15)).replacen(
        "components: {",
        r#"components: {"Water": {"amount": Int(500), "most": Int(6000)}, "#,
        1,
    );
    let scene = with_parts(Scene::new("plan-pair").housed(2), "hearth", &parts)
        .work_stack("blocks", "stone-block", 6, "workshop-2")
        .work_add(&cask)
        .work_add(
            r#"(id: "site", at: (23, 14), components: {"Mark": {"kind": Int(2), "what": Int(3)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#,
        )
        .work_add(&loose("bars-a", "steel-bar", 3, (21, 14)))
        .work_add(&loose("bars-b", "steel-bar", 2, (21, 15)));
    let built = |world: &World| {
        values(world, "Workshop")
            .iter()
            .any(|(_, shop)| shop[0] == 3)
    };
    let (world, done) = scene.play_until(4800, built);
    assert!(done, "built");
    let bars: u32 = values(&world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind_number("steel-bar")
                && value(&world, "Attached", *slot).unwrap()[2] == 0
        })
        .map(|(_, stack)| stack[1])
        .sum();
    assert_eq!(bars, 3, "three left of five");
}

#[test]
fn a_workshop_of_wood_is_planned_while_there_is_a_tree_to_fell() {
    // D-583: a forge of a log, and not one lying about. Before, with none, the
    // plan had no bench of wood, however many trees stood round it.
    let hall = with_parts(
        Scene::new("plan-hall")
            .ladder()
            .housed(1)
            .well_at((28, 16))
            .work_stack("blocks", "stone-block", 30, "workshop-2"),
        "forge",
        &[("log", 1)],
    );
    let tree = Scene::new("work-fell").line("tree-0").to_string();
    let sited = |scene: &Scene| {
        let (_, sited) = scene.play_until(4000, |world| {
            let mut marks = values(world, "Mark").into_iter();
            marks.any(|(_, mark)| mark[..2] == [2, 0])
        });
        sited
    };
    assert!(!sited(&hall), "no log, and nothing to fell for one");
    assert!(sited(&hall.work_add(&tree)));
}

/// A stack of `count` of `kind`, `id`, lying loose at `(x, y)`.
fn loose(id: &str, kind: &str, count: u32, (x, y): (i32, i32)) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number(kind)
    )
}

#[test]
fn a_stairs_place_the_plan_marked_is_rubbed_out_once_the_stair_stands() {
    // The architect's hall over a level of rock, a stair built in it where
    // the plan had marked its place (D-276): the mark is done, and gone.
    let scene = Scene::new("plan-below").work_stair((20, 15)).work_add(
        r#"(id: "stair-mark", at: (20, 15), components: {"Mark": {"kind": Int(8), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}}),"#,
    );
    let marked = |world: &World| values(world, "Mark").iter().any(|(_, mark)| mark[0] == 8);
    assert!(marked(&scene.play(0)), "marked at first");
    assert!(!marked(&scene.play(1)), "rubbed out");
}

#[test]
fn the_weighing_architect_lays_out_a_bedroom_and_digs_to_ore() {
    // D-332: the architect's hall, the architect weighing its options
    // rather than walking the ladder, and looking as often as the ladder
    // does. Short of a room, it lays one out, dug into the rock with one
    // door, and it digs toward the ore.
    let scene = Scene::new("plan-hall").work_stack("blocks", "stone-block", 8, "workshop-2");
    let weighing =
        |composition: &str| composition.replace("\"look_slowly\": 600", "\"look_slowly\": 20");
    let world = scene.play_composed(1500, weighing);
    let marked = |kind: u32| {
        values(&world, "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == kind)
            .count()
    };
    let doors = values(&world, "Door").len() + marked(5);
    assert_eq!(doors, 1, "one bedroom's door, marked or built");
    let (_, mined) = plan_dug(&world);
    assert!(mined > 0, "dug toward the ore");
    // With no blocks in the store, the same: the stones its own rock
    // leaves are its door's and bed's blocks.
    let bare = Scene::new("plan-hall").play_composed(1500, weighing);
    let doors = values(&bare, "Door").len()
        + values(&bare, "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == 5)
            .count();
    assert_eq!(doors, 1);
}

#[test]
fn with_a_debtor_owing_past_the_limit_and_no_cell_the_plan_marks_a_room_more() {
    // An architect and a mason, each with a room begun: no room short.
    // The mason owes the colony past the limit, and the colony has no
    // cell: the plan marks a room's door more, for the cell (D-336).
    let scene = Scene::new("plan-pair").housed(2);
    let doors = |scene: &Scene| {
        values(&scene.play(300), "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == 5)
            .count()
    };
    let debtor = scene.clone().with(
        "dwarf-1",
        "Account",
        "balance",
        r#"Int(-50), "over": Int(1)"#,
    );
    assert!(doors(&debtor) > doors(&scene));
}

#[test]
fn wages_paid_bound_the_work_the_architect_marks() {
    // The architect's hall, weighed: with no wage ever paid there is no
    // budget, and it marks what it would. Its dwarf paid a million coins
    // at the last payday for a payday's work, a coin paying for no work
    // at all, the budget is none, and it marks only what it must (D-334,
    // D-354).
    let scene = Scene::new("plan-hall").housed(1);
    let paid = |scene: Scene| {
        let line = scene.line("dwarf-0").to_string();
        let changed = line.replacen(
            r#""Account": {"#,
            r#""Account": {"earned": Int(1000000), "#,
            1,
        );
        Scene(scene.0.replacen(&line, &changed, 1))
    };
    let marks = |scene: &Scene| {
        let world = scene.play_composed(200, |composition: &str| {
            composition.replace("\"look_slowly\": 600", "\"look_slowly\": 20")
        });
        values(&world, "Mark").len()
    };
    let free = marks(&scene);
    let bound = marks(&paid(scene));
    assert!(bound < free, "{bound} marked of {free}");
}

#[test]
fn with_the_drafting_table_below_the_stockpile_is_laid_out_down_there() {
    // D-297, D-493: the drafting table on the level below, in a hall dug
    // there, and no stockpile yet: the plan lays one out on that level.
    let hall = |(x, y): (i32, i32)| (16..=28).contains(&x) && (12..=16).contains(&y);
    let below = |line: &str| {
        line.replace(
            r#""Tile": {"x": X(0), "y": Y(0)}"#,
            r#""Tile": {"x": X(0), "y": Y(0), "z": Int(1)}"#,
        )
    };
    let scene = Scene::new("plan-below")
        .work_dig(1, hall)
        .work_stair((22, 15))
        .work_on_level("dwarf-0", 1);
    let table = scene.line("workshop-6").to_string();
    let scene = Scene(scene.0.replacen(&table, &below(&table), 1));
    // Things of a sort lie about down there, more than wait for a pile.
    let scene = (17..29).fold(scene, |scene, x| {
        scene.work_add(&below(&format!(
            r#"(id: "stone-{x}", at: ({x}, 16), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        )))
    });
    let piles = |world: &World| -> Vec<u32> {
        values(world, "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == 3)
            .filter_map(|&(slot, _)| value(world, "Tile", slot))
            .map(|tile| tile[2])
            .collect()
    };
    let (world, laid) = scene.play_until(1500, |world| !piles(world).is_empty());
    assert!(laid, "a stockpile");
    assert!(piles(&world).iter().all(|&z| z == 1), "below");
}

#[test]
fn a_stockpile_marked_below_by_the_workshops_stays_as_one_left_above_goes() {
    // D-500: the drafting table on the first level, with a stockpile's
    // tile beside it and one on the level below, where most workshops may
    // be (D-421): both stay. With the table below, the one above goes
    // (D-297). Before, the one below was rubbed out as it was marked, and
    // marked again, for ever.
    let on = |z: i32| format!(r#""Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}"#);
    let pile = |id: &str, z: i32| {
        format!(
            r#"(id: "{id}", at: (20, 14), components: {{"Mark": {{"kind": Int(3), "what": Int(0)}}, {}}}),"#,
            on(z)
        )
    };
    let scene = Scene::new("plan-below")
        .work_dig(1, |(x, y)| (16..=28).contains(&x) && (12..=16).contains(&y))
        .work_stair((22, 15))
        .work_add(&pile("above", 0))
        .work_add(&pile("below", 1));
    let left = |scene: &Scene| {
        let mut piles: Vec<u32> = values(&scene.play(3), "Mark")
            .iter()
            .filter(|(_, mark)| mark[0] == 3)
            .filter_map(|&(slot, _)| {
                let at = if slot == scene.slot("above") { 0 } else { 1 };
                [scene.slot("above"), scene.slot("below")]
                    .contains(&slot)
                    .then_some(at)
            })
            .collect();
        piles.sort_unstable();
        piles
    };
    assert_eq!(left(&scene), [0, 1]);
    let table = scene.line("workshop-6").to_string();
    let moved = table.replace(r#""Tile": {"x": X(0), "y": Y(0)}"#, &on(1));
    assert_eq!(left(&Scene(scene.0.replacen(&table, &moved, 1))), [1]);
}
