//! Picks and tools wear with work, wear through, and are mended (D-142).

use super::*;

impl Scene {
    /// The scene with the thing `id` worn `used` ticks of work.
    pub(super) fn wear_worn(self, id: &str, used: u32) -> Self {
        let line = self.line(id).to_string();
        let worn = line.replacen(
            "components: {",
            &format!(r#"components: {{"Wear": {{"used": Int({used})}}, "#),
            1,
        );
        Self(self.0.replacen(&line, &worn, 1))
    }
}

/// How many things of `kind` are in `container`.
fn wear_in(world: &World, kind: u32, container: u32) -> u32 {
    values(world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind
                && value(world, "Attached", *slot).is_some_and(|link| link[0] == container)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}

#[test]
fn a_pick_worn_through_leaves_its_scrap_in_the_pack_and_its_dwarf_digs_on_by_hand() {
    // A dwarf digging ore with a plain pick five ticks from worn through.
    let scene = Scene::new("work-ore").wear_worn("pick-0", 1195);
    let world = scene.play(20);
    let dwarf = scene.slot("dwarf-0");
    assert_eq!(
        values(&world, "Stack")
            .iter()
            .filter(|(_, stack)| stack[0] == kind_number("pick"))
            .count(),
        0,
        "the pick is gone"
    );
    assert_eq!(
        wear_in(&world, kind_number("iron-scrap"), scene.slot("backpack-0")),
        1,
        "its iron in the pack"
    );
    assert!(
        values(&world, "Note")
            .iter()
            .any(|(_, note)| note[0] == dwarf && note[2] == common_components::chronicle::WORE_OUT),
        "noted"
    );
    // It digs on with its hands, a tile of ore in a while.
    let mined = |world: &World| values(world, "Colony")[0].1[0];
    let later = scene.play(400);
    assert!(mined(&later) > mined(&world), "it digs on by hand");
}

#[test]
fn a_smith_mends_a_pick_worn_half_through_with_a_bar_and_wants_one_without() {
    // A smith by the anvil with a steel pick worn over half through in
    // its pack, and a steel bar.
    let steel_pick = kind_number("steel-pick");
    let bar = kind_number("steel-bar");
    let scene = Scene::new("mend")
        .work_stack("worn-pick", "steel-pick", 1, "backpack-0")
        .wear_worn("worn-pick", 1300);
    let mended = scene
        .clone()
        .work_stack("bar", "steel-bar", 1, "backpack-0")
        .play(900);
    let picks: Vec<Option<u32>> = values(&mended, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == steel_pick)
        .map(|(slot, _)| value(&mended, "Wear", slot).map(|wear| wear[0]))
        .collect();
    assert_eq!(picks.len(), 1);
    assert!(picks[0].is_none_or(|used| used < 1300), "as new: {picks:?}");
    assert_eq!(
        wear_in(&mended, bar, scene.slot("backpack-0")),
        0,
        "the bar spent"
    );
    // Without a bar, it wants one, while there is one to come by: one
    // lying in the hall; with none anywhere and none to be made, it asks
    // for none, and for what it can come by instead (D-344). Belted, so
    // that the stone it digs, which it keeps to sharpen a pick on
    // (D-203), is taken up with its pick hung from its belt, not put
    // down.
    let belted = scene.clone().work_belt("belt", "dwarf-0");
    let want = |scene: &Scene| value(&scene.play(60), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    let lying = belted.clone().work_add(&format!(
        r#"(id: "lying-bar", at: (20, 13), components: {{"Stack": {{"kind": Int({bar}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
    ));
    assert_eq!(want(&lying), bar);
    assert_ne!(want(&belted), bar);
}

#[test]
fn a_miner_sharpens_its_pick_at_the_forge_on_a_stone() {
    // A miner by a forge with a spare plain pick in its pack worn past
    // half through (a plain pick lasts 1,200 ticks of work), and a plain
    // stone. It grinds the pick's point again on the stone: as new, and
    // no iron bar, which it has none of, spent (D-195, D-203). A pick
    // worn less than half through it leaves be. Before, a plain pick was
    // mended only with an iron bar, found from the eighth level down;
    // and then sharpened with coal, found from the fifth, so that no
    // pick was sharpened before it wore through (D-203).
    let scene = Scene::new("sharpen")
        .work_stack("worn-pick", "pick", 1, "backpack-0")
        .work_stack("stone", "stone", 1, "backpack-0");
    // How worn the spare is, after a while.
    let wear = |used: u32| {
        let scene = scene.clone().wear_worn("worn-pick", used);
        let world = scene.play(600);
        value(&world, "Wear", scene.slot("worn-pick")).map_or(0, |wear| wear[0])
    };
    assert!(wear(700) < 600, "as new");
    assert_eq!(wear(400), 400, "left be");
}

#[test]
fn a_miner_sharpens_the_pick_it_digs_with_before_it_digs_on() {
    // The miner by the forge digs with a plain pick, a stone in its pack,
    // the plan in force and twelve tiles of rock round it marked to dig,
    // more than what is left of the pick digs. The blunter its pick, the
    // more it would sharpen it, against keeping on at mining (D-203):
    // worn past half through, it sharpens the pick before it wears
    // through and digs on with it sharp; worn a sixth through, it digs
    // on, its pick not yet blunt enough. Before, a miner dug on while
    // rock was marked until the pick wore through, and no pick was ever
    // sharpened in the colony.
    let pick = kind_number("pick");
    let scene = (15..=20)
        .flat_map(|x| [(x, 10), (x, 14)])
        .fold(Scene::new("sharpen"), |scene, (x, y)| {
            scene.work_add(&format!(
                r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
            ))
        })
        .work_stack("stone", "stone", 1, "backpack-0");
    // The plan in force, as with an architect at its table.
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    // Whether, after a while, it digs with a pick less than half worn.
    let sharp = |used: u32| {
        let world = scene.clone().wear_worn("pick-0", used).play_with(
            600,
            &[
                "tasks", "think", "craft", "wear", "dig", "walk", "place", "grasp",
            ],
        );
        values(&world, "Stack").into_iter().any(|(slot, stack)| {
            stack[0] == pick && value(&world, "Wear", slot).is_none_or(|wear| wear[0] < 600)
        })
    };
    assert!(sharp(700), "sharpened, and dug on with");
    assert!(!sharp(200), "dug on, not yet blunt");
}

#[test]
fn a_miner_keeps_a_stone_it_comes_by_to_sharpen_its_pick() {
    // The miner by the forge, belted, the plan in force, twelve tiles of
    // rock round it marked to dig, and a plain stone lying loose beside
    // it. What would sharpen the pick it digs with is worth keeping to
    // it, one while it carries none (D-203): it takes the stone up. With
    // one in its pack already, it leaves it lying. Before, a miner kept
    // nothing to sharpen its pick with, and had nothing when it blunted.
    let scene = (15..=20)
        .flat_map(|x| [(x, 10), (x, 14)])
        .fold(Scene::new("sharpen").work_belt("belt", "dwarf-0"), |scene, (x, y)| {
            scene.work_add(&format!(
                r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
            ))
        })
        .work_add(&format!(
            r#"(id: "loose-stone", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        ));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    // Whether the stone still lies loose after a while.
    let lying = |scene: &Scene| {
        let systems = [
            "tasks", "think", "perceive", "craft", "wear", "dig", "walk", "place", "grasp",
        ];
        let world = scene.play_with(300, &systems);
        value(&world, "Attached", scene.slot("loose-stone")).is_some_and(|link| link[2] == LOOSE)
    };
    assert!(!lying(&scene), "taken up");
    let one = scene
        .clone()
        .work_stack("own-stone", "stone", 1, "backpack-0");
    assert!(lying(&one), "left lying");
}

#[test]
fn a_masons_chisel_wears_as_it_dresses_stone() {
    // A mason by its bench with stone and a bronze chisel.
    let first = Scene::new("swap");
    let scene = first
        .work_stack("chisel", "bronze-chisel", 1, "backpack-0")
        .work_stack("stones", "stone", 3, "backpack-0");
    let world = scene.play(600);
    let used = value(&world, "Wear", scene.slot("chisel")).map_or(0, |wear| wear[0]);
    assert!(used > 0, "worn {used}");
}

#[test]
fn a_dwarf_whose_pick_wore_through_takes_up_one_lying_loose_that_nobody_uses() {
    // As above, with a plain pick lying beside it that no dwarf works
    // with.
    let scene = Scene::new("work-ore").wear_worn("pick-0", 1195).work_add(&format!(
        r#"(id: "spare", at: (15, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("pick")
    ));
    let world = scene.play(300);
    assert_eq!(
        value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[7],
        scene.slot("spare"),
        "its pick now"
    );
}

/// The kind the second miner of `pick-want` asks for aloud, in a tick of
/// its tasks.
fn pick_wanted(scene: &Scene) -> u32 {
    let world = scene.play_with(1, &["tasks"]);
    value(&world, "Barter", scene.slot("dwarf-1")).unwrap()[3]
}

#[test]
fn a_miner_wants_no_pick_another_works_with() {
    // The second miner, with a plain pick, has three copper bars and a
    // handle for a copper pick at the anvil. The first's steel pick is
    // faster, but it is that miner's own to work with, never offered
    // (D-180): it asks for the copper pick. A spare steel pick lying
    // loose it would ask for.
    let scene = Scene::new("pick-want")
        .work_stack("bars", "copper-bar", 3, "backpack-1")
        .work_stack("handle", "tool-handle", 1, "backpack-1");
    assert_eq!(pick_wanted(&scene), kind_number("copper-pick"));
    let spare = scene.work_add(&format!(
        r#"(id: "spare", at: (15, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("steel-pick")
    ));
    assert_eq!(pick_wanted(&spare), kind_number("steel-pick"));
}

#[test]
fn a_miner_wants_a_pick_there_are_makings_enough_for() {
    // With one steel bar, short of the two a steel pick takes, and no
    // smelter to make another, it asks for the copper pick it has the
    // makings of; with two, for the faster steel pick (D-180).
    let scene = Scene::new("pick-want")
        .work_stack("bars", "copper-bar", 3, "backpack-1")
        .work_stack("handle", "tool-handle", 1, "backpack-1");
    let one = scene
        .clone()
        .work_stack("steel", "steel-bar", 1, "backpack-1");
    assert_eq!(pick_wanted(&one), kind_number("copper-pick"));
    let two = scene.work_stack("steel", "steel-bar", 2, "backpack-1");
    assert_eq!(pick_wanted(&two), kind_number("steel-pick"));
}

#[test]
fn a_miner_whose_pick_wore_through_wants_a_pick_before_a_faster_tool() {
    // Its plain pick worn through, the second miner has the makings of a
    // copper pick, and of a joiner's mallet for the carpenter's bench,
    // whose work suits a miner (it makes stone picks there). A pick
    // would speed its digging from bare hands by more than the mallet
    // its bench work: it asks for the pick (D-180).
    let scene = Scene::new("pick-want")
        .wear_worn("pick-1", 1199)
        .work_stack("bars", "copper-bar", 3, "backpack-1")
        .work_stack("handle", "tool-handle", 1, "backpack-1")
        .work_stack("haft", "wooden-haft", 1, "backpack-1")
        .work_stack("plank", "timber-plank", 1, "backpack-1");
    assert_eq!(pick_wanted(&scene), kind_number("copper-pick"));
}

#[test]
fn a_dwarf_offers_a_spare_pick_to_one_heard_wanting_a_faster_one() {
    // The second miner, with coins to spare, wants a copper pick aloud,
    // for its makings. The first carries a spare stone pick, slower, and
    // of no use to it with its steel one: it offers it, at what the
    // copper pick's bid comes to for a pick that digs as fast as a stone
    // one does (D-142). Without the second's makings, nobody wants a pick
    // and it offers nothing.
    let spare = Scene::new("pick-want")
        .work_stack("spare", "stone-pick", 1, "backpack-0")
        .work_stack("purse", "coin", 200, "backpack-1");
    let wanting = spare
        .clone()
        .work_stack("bars", "copper-bar", 3, "backpack-1")
        .work_stack("handle", "tool-handle", 1, "backpack-1");
    let offered = |scene: &Scene| {
        let world = scene.play(120);
        value(&world, "Barter", scene.slot("dwarf-0")).unwrap()[0] == scene.slot("spare")
    };
    assert!(offered(&wanting));
    assert!(!offered(&spare));
}

#[test]
fn a_dwarf_turning_to_another_recipe_at_its_bench_makes_that_one() {
    // The second miner carries six planks and a haft: the makings of a
    // joiner's mallet, which it wants for the carpenter's bench, and of
    // pegs, twelve to a plank, which the bench's work takes. Once it
    // has the twelve that work takes, it turns to another recipe at the
    // same bench, and makes that, not more pegs (D-185); before, any
    // craft at the bench it worked at counted as what it was doing, and
    // it made pegs of every plank, 72 of them. The mallet, asked for,
    // is made first since bids count (D-376), and the work it speeds
    // turns the twelve pegs into chairs: still one plank of pegs; and a
    // second for the frame of a pack, since those are made (D-525).
    let scene = Scene::new("pick-want")
        .work_stack("planks", "timber-plank", 6, "backpack-1")
        .work_stack("haft", "wooden-haft", 1, "backpack-1");
    let world = scene.play(900);
    let count = |kind: &str| super::work::work_count(&world, kind).0;
    assert_eq!(count("joiners-mallet"), 1);
    assert_eq!(count("wooden-peg") + 6 * count("timber-chair"), 24);
}
