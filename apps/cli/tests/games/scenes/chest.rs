//! Chests of their own (D-167): a dwarf puts away what it carries of
//! its own and has no use for now in a chest of its own, buying one of
//! the colony first, at its worth; a chest that locks has a key cut for
//! whoever owns it.

use super::*;

impl Scene {
    /// The scene with a thing of the catalogue's `kind`, `id`, owned by
    /// `owner`, in `container`.
    fn chest_owned(self, id: &str, kind: &str, container: &str, owner: &str) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("{owner}"))}}, "Attached": {{"to": Signal(Entity("{container}")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        ))
    }

    /// The scene with a chest of the catalogue's `kind`, `id`, lying at
    /// `at`, owned by `owner`, if anyone, with room for ten.
    fn chest_lying(self, id: &str, kind: &str, (x, y): (i32, i32), owner: Option<&str>) -> Self {
        let owned = owner.map_or(String::new(), |owner| {
            format!(r#", "Owner": {{"by": Signal(Entity("{owner}"))}}"#)
        });
        self.work_add(&format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(10)}}{owned}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        ))
    }
}

/// What `id` hangs from in `world`.
fn in_what(world: &World, scene: &Scene, id: &str) -> u32 {
    value(world, "Attached", scene.slot(id)).unwrap()[0]
}

#[test]
fn a_dwarf_buys_a_chest_of_the_colony_and_puts_its_things_away_in_it() {
    // The miner with a gold goblet of its own, a chest of the colony's
    // lying in the hall, worth three.
    let scene = Scene::new("barter")
        .chest_owned("goblet", "gold-goblet", "backpack-0", "dwarf-0")
        .chest_lying("chest", "stalk-chest", (17, 11), None);
    let world = scene.play(300);
    assert_eq!(in_what(&world, &scene, "goblet"), scene.slot("chest"));
    let owner = value(&world, "Owner", scene.slot("chest")).unwrap()[0];
    assert_eq!(owner, scene.slot("dwarf-0"), "its own");
    let balance = value(&world, "Account", scene.slot("dwarf-0")).unwrap()[0] as i32;
    assert_eq!(balance, -3, "at its worth");
    // It locks: a key cut for it in the miner's pack opens it.
    let key = value(&world, "Lock", scene.slot("chest")).unwrap()[0];
    assert_eq!(
        value(&world, "Attached", key).unwrap()[0],
        scene.slot("backpack-0")
    );
}

#[test]
fn a_dwarf_puts_its_things_in_its_own_chest_for_nothing() {
    let scene = Scene::new("barter")
        .chest_owned("goblet", "gold-goblet", "backpack-0", "dwarf-0")
        .chest_lying("chest", "timber-chest", (17, 11), Some("dwarf-0"))
        .chest_lying("other", "stalk-chest", (19, 13), None);
    let world = scene.play(300);
    assert_eq!(in_what(&world, &scene, "goblet"), scene.slot("chest"));
    assert!(
        value(&world, "Owner", scene.slot("other")).is_none(),
        "not bought"
    );
    let balance = value(&world, "Account", scene.slot("dwarf-0")).unwrap()[0] as i32;
    assert_eq!(balance, 0);
}

#[test]
fn a_chest_passed_to_another_has_its_lock_changed_and_a_key_cut_for_it() {
    // The smith's chest, locked to a key the miner carries.
    let scene = Scene::new("barter")
        .chest_lying("chest", "stalk-chest", (17, 11), Some("dwarf-1"))
        .with("chest", "Container", "capacity", "Int(10)");
    let line = scene.line("chest").to_string();
    let locked = line.replacen(
        r#""Container": {"capacity": Int(10)}"#,
        r#""Container": {"capacity": Int(10)}, "Lock": {"key": Signal(Entity("old-key")), "slot": Bool(false)}"#,
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &locked, 1)).work_add(&format!(
        r#"(id: "old-key", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Opens": {{"lock": Signal(Entity("chest"))}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("brass-key")
    ));
    let world = scene.play_with(2, &["society"]);
    let key = value(&world, "Lock", scene.slot("chest")).unwrap()[0];
    assert_eq!(
        value(&world, "Attached", key).unwrap()[0],
        scene.slot("backpack-1")
    );
    // The old key handed in, not left in the miner's pack to open
    // nothing (D-194).
    assert_eq!(chest_count(&world, "brass-key"), 0, "the old key");
}

/// How many of `kind` there are in `world`, in all its stacks.
fn chest_count(world: &World, kind: &str) -> u32 {
    let kind = kind_number(kind);
    values(world, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == kind)
        .map(|(_, stack)| stack[1])
        .sum()
}

/// The scene `pick-want` with its second miner of the role `role`.
fn chest_as(role: &str) -> Scene {
    Scene::new("pick-want").with(
        "dwarf-1",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", role)),
    )
}

#[test]
fn a_pickless_dwarf_keeps_the_haft_it_would_make_a_pick_of_out_of_its_chest() {
    // The second dwarf of `pick-want`, a smith, carries a wooden haft of
    // its own, with its chest lying by. With its pick it has no use for
    // the haft and puts it away (D-167). With its pick worn through, the
    // haft is what it would make a stone pick of (D-137): it keeps it
    // (D-189). Before, it put it away and made two more, again
    // and again.
    let scene = chest_as("smith")
        .chest_owned("haft", "wooden-haft", "backpack-1", "dwarf-1")
        .chest_lying("chest", "timber-chest", (17, 13), Some("dwarf-1"));
    let with_pick = scene.play(300);
    assert_eq!(in_what(&with_pick, &scene, "haft"), scene.slot("chest"));
    let pickless = scene.wear_worn("pick-1", 1199);
    let world = pickless.play(300);
    assert_ne!(in_what(&world, &pickless, "haft"), pickless.slot("chest"));
}

#[test]
fn what_a_dwarf_put_away_in_its_chest_counts_as_made() {
    // The second dwarf of `pick-want`, a carpenter, its pick worn
    // through, carries two planks, of which it would make hafts for a
    // stone pick (D-183). With two hafts of its own put away in its chest,
    // it has made enough and makes no more (D-189); with the chest empty,
    // it makes some.
    let scene = chest_as("carpenter")
        .wear_worn("pick-1", 1199)
        .work_stack("planks", "timber-plank", 2, "backpack-1")
        .chest_lying("chest", "timber-chest", (17, 13), Some("dwarf-1"));
    let empty = scene.clone().play(600);
    // Made: the hafts there are, and those in the stone picks made of
    // them and the stone the other digs (D-193).
    let made = chest_count(&empty, "wooden-haft") + chest_count(&empty, "stone-pick");
    assert!(made >= 2, "made");
    let stocked = scene
        .chest_owned("hafts", "wooden-haft", "chest", "dwarf-1")
        .with("hafts", "Stack", "count", "Int(2)");
    let world = stocked.play(600);
    assert_eq!(chest_count(&world, "wooden-haft"), 2, "none made");
}

#[test]
fn chests_are_made_while_the_colony_has_few_to_sell_however_many_are_owned() {
    // A carpenter by its bench with logs in its store, which it makes
    // planks of, and pegs in its pack, where it keeps what it makes. The colony makes wooden chests while
    // fewer than two lie about for sale: with two lying, none; with both
    // owned, more (D-259). Seen in what the carpenter sets out to make:
    // before D-413 the planks and pegs were in its store, and the chests
    // made counted, but in the store they are its outputs now, far past
    // their space, and are carried out.
    let chest = recipe_number("timber-chest");
    let sets_out = |owner: Option<&str>| {
        let scene = chest_as("carpenter")
            .work_stack("logs", "log", 40, "workshop-12")
            .work_stack("pegs", "wooden-peg", 24, "backpack-1")
            .chest_lying("chest-a", "timber-chest", (17, 13), owner)
            .chest_lying("chest-b", "timber-chest", (18, 13), owner);
        let carpenter = scene.slot("dwarf-1");
        let lying = [scene.slot("chest-a"), scene.slot("chest-b")];
        // Whether it sets out to make one while both lie for sale as they
        // did: a dwarf may buy one meanwhile, and then one is wanted.
        scene
            // Its packs, chairs and tables first (D-525): by the 7,400th tick,
            // a breath between each (D-558).
            .play_until(9000, |world| {
                let as_they_were = lying
                    .iter()
                    .all(|&chest| value(world, "Owner", chest).is_some() == owner.is_some());
                as_they_were
                    && value(world, "Mind", carpenter)
                        .is_some_and(|mind| mind[0] == word("tasks", "craft") && mind[6] == chest)
            })
            .1
    };
    assert_eq!((sets_out(None), sets_out(Some("dwarf-0"))), (false, true));
}

/// The number of the recipe that makes `kind`.
fn recipe_number(kind: &str) -> u32 {
    let (world, _) = Scene::new("pick-want").start(None);
    values(&world, "Recipe")
        .into_iter()
        .find(|(_, recipe)| recipe[8] == kind_number(kind))
        .map(|(_, recipe)| recipe[0])
        .unwrap()
}

#[test]
fn a_dwarf_keeps_its_own_waterskin_out_of_its_chest() {
    // The second dwarf of `pick-want` owns a second waterskin, and a
    // haft, with its chest lying by: the haft it puts away, the skin it
    // keeps (D-267). Before, a newcomer put its only skin away, and walked
    // to a pool for every drink.
    let scene = chest_as("smith")
        .chest_owned("haft", "wooden-haft", "backpack-1", "dwarf-1")
        .work_add(&format!(
            r#"(id: "skin", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Water": {{"amount": Int(600), "most": Int(1200)}}, "Drink": {{"from": Signal(None)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(Entity("backpack-1")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("waterskin")
        ))
        .chest_lying("chest", "timber-chest", (17, 13), Some("dwarf-1"));
    let world = scene.play(300);
    assert_eq!(in_what(&world, &scene, "haft"), scene.slot("chest"));
    assert_ne!(in_what(&world, &scene, "skin"), scene.slot("chest"));
}

#[test]
fn a_dwarf_puts_a_spare_pick_away_and_keeps_the_one_it_digs_with() {
    // As above, a second stone pick of its own in its pack beside the pick
    // it digs with: the spare it puts away in its chest, its own pick it
    // keeps, put in its pack to free its hands for the spare, not set
    // down (D-382). Before, a spare was no keepsake, and spares set down
    // by the mines were taken by those with none.
    let scene = chest_as("smith")
        .chest_owned("spare", "stone-pick", "backpack-1", "dwarf-1")
        .chest_lying("chest", "timber-chest", (17, 13), Some("dwarf-1"));
    let world = scene.play(300);
    assert_eq!(in_what(&world, &scene, "spare"), scene.slot("chest"));
    assert_ne!(in_what(&world, &scene, "pick-1"), scene.slot("chest"));
}

#[test]
fn what_a_dwarf_set_down_of_its_own_counts_as_made() {
    // As above, but the two hafts of its own lie loose beside it, as
    // what it makes is set down with its pack full (D-279): it has made
    // enough, and takes up its own for its pick (D-282). Before, it made them again and
    // again, as the smiths did brass keys, 30 of them, in iteration 43's
    // run.
    let scene = chest_as("carpenter")
        .wear_worn("pick-1", 1199)
        .work_stack("planks", "timber-plank", 2, "backpack-1")
        .work_add(&format!(
            r#"(id: "hafts", at: (17, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(2)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("wooden-haft")
        ));
    let world = scene.play(600);
    // The hafts there are and those in stone picks (D-193): no more than
    // its own two.
    let made = chest_count(&world, "wooden-haft") + chest_count(&world, "stone-pick");
    assert!(made <= 2, "made {made}");
}

#[test]
fn a_dwarf_puts_away_the_tool_of_a_trade_not_its_own() {
    // The miner with a joiner's mallet of its own, a tool of the
    // carpenter's bench, most of whose work is a carpenter's, and its
    // chest lying by: it puts the mallet away, as any thing it has no use
    // for (D-283). A carpenter keeps it. Before, any tool at all was kept,
    // and packs full of other trades' tools had no room for what their
    // own work wanted: in iteration 45's run three miners with no pick
    // carried hafts to make one of, and had no room for the stones.
    let scene = Scene::new("barter")
        .chest_owned("mallet", "joiners-mallet", "backpack-0", "dwarf-0")
        .chest_lying("chest", "timber-chest", (17, 11), Some("dwarf-0"));
    let world = scene.play(300);
    assert_eq!(in_what(&world, &scene, "mallet"), scene.slot("chest"));
    let carpenter = scene.with(
        "dwarf-0",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", "carpenter")),
    );
    let world = carpenter.play(300);
    assert_ne!(
        in_what(&world, &carpenter, "mallet"),
        carpenter.slot("chest")
    );
}

#[test]
fn a_pickless_dwarf_keeps_one_haft_and_puts_away_another() {
    // As above, the smith's pick worn through, but with two hafts of its
    // own, each a thing of its own, as hafts do not stack: it keeps the
    // one it would make a stone pick of, and puts the other away
    // (D-284). Before, it kept every haft and tool handle it had: in
    // iteration 46's run a miner with no pick carried three stacks of
    // tool handles and two hafts, and had no room for a pick's stones.
    let scene = chest_as("smith")
        .chest_owned("haft", "wooden-haft", "backpack-1", "dwarf-1")
        .chest_owned("spare", "wooden-haft", "backpack-1", "dwarf-1")
        .chest_lying("chest", "timber-chest", (17, 13), Some("dwarf-1"))
        .wear_worn("pick-1", 1199);
    let world = scene.play(300);
    let put_away = ["haft", "spare"]
        .iter()
        .filter(|id| in_what(&world, &scene, id) == scene.slot("chest"))
        .count();
    assert_eq!(put_away, 1);
}

#[test]
fn a_miner_with_no_pick_asks_for_a_pick_before_its_other_trades_tools() {
    // A miner and potter, its pick worn through, by a potter's wheel, a
    // potter's rib lying by: what
    // it wants aloud is a pick, or what makes one, before the potter's
    // tools it could come by sooner (D-295). Before, it asked for a
    // potter's rib, and the colony's last miners dug nothing.
    let scene = Scene::new("pick-potter")
        .with(
            "dwarf-0",
            "Role",
            "held",
            &format!(
                "Int({})",
                (1 << word("roles", "miner")) | (1 << word("roles", "potter"))
            ),
        )
        .wear_worn("pick-0", 1199)
        .work_add(&format!(
            r#"(id: "rib", at: (17, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("potters-rib")
        ));
    let world = scene.play(30);
    let want = value(&world, "Barter", scene.slot("dwarf-0")).unwrap()[3];
    let toward_a_pick = [
        "pick",
        "stone-pick",
        "copper-pick",
        "bronze-pick",
        "iron-pick",
        "steel-pick",
        "wooden-haft",
        "stone",
        "stalk-plank",
        "timber-plank",
    ];
    assert!(
        toward_a_pick.iter().any(|&kind| kind_number(kind) == want),
        "{want}"
    );
}

#[test]
fn a_full_pack_does_not_keep_a_dwarf_from_making_its_pick() {
    // The carpenter, its pick worn through, two planks and two hafts in
    // its pack, one for a mallet, the pack filled with other things: it makes its stone pick of
    // the haft all the same, what it makes set down or taken up as its
    // pack has no room for it (D-279).
    let scene = ["stone", "shale", "bluecap", "lampnut", "bitterleaf"]
        .iter()
        .fold(
            chest_as("carpenter")
                .wear_worn("pick-1", 1199)
                .work_stack("planks", "timber-plank", 2, "backpack-1")
                .work_stack("haft", "wooden-haft", 2, "backpack-1"),
            |scene, kind| scene.work_stack(&format!("filler-{kind}"), kind, 1, "backpack-1"),
        );
    let world = scene.play(900);
    assert_eq!(chest_count(&world, "stone-pick"), 1);
}
