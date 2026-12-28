//! Each recipe of the catalogue made, in a scene of its own (D-376): the
//! recipe's workshop, each of its makings on a stockpile of its own, a dwarf
//! of its trade beside it, and the thing it makes asked for, heard by the
//! dwarf (D-378): it fetches them, then makes the thing.
//! Recorded, each play is the recipe's demonstration, watched from the
//! wiki's page of what it makes.

use super::*;

/// The stockpiles, one for each making, each a tile apart from the others
/// so that each fetch is its own walk: east of the dwarf, who stands at
/// (6, 3), the workshop's bay running from 2 to 4 on row 3; then
/// north-east and south-east. The first on the bay's row: a mint's smith
/// fetches its bar from there, and from (8, 1) or (11, 3) never did.
const PILES: [(i32, i32); 3] = [(8, 3), (11, 1), (11, 5)];

/// A mark's kind for a tile of a stockpile (D-128).
const PILE_MARK: u32 = 3;

/// An errand's first step: fetching its thing (D-128).
const FETCH: u32 = 1;

/// The catalogue's kinds' names, by number.
fn kind_names() -> Vec<String> {
    let kinds = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/data/content/kinds.ron"),
    )
    .unwrap();
    kinds
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("(name: \""))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

/// What a recipe's demonstration is watched for as it is played back
/// (D-403), and what is said then: the dwarf setting out to fetch each of
/// its makings, said over the dwarf; each picked up, said over it; the
/// crafting, said over the dwarf as long as it goes on; and the thing made, said
/// over it, the scene held still a moment.
fn watches(recipe: &[u32], names: &[String]) -> String {
    let named = |kind: u32| names[kind as usize].replace('-', " ");
    let makes = recipe[8];
    let mut watches: Vec<String> = [
        (recipe[2], recipe[3]),
        (recipe[4], recipe[5]),
        (recipe[6], recipe[7]),
    ]
    .into_iter()
    .filter(|&(_, count)| count > 0)
    .flat_map(|(kind, count)| {
        let many = if count > 1 { format!(" ({count} needed)") } else { String::new() };
        // Setting out for it: a dwarf's errand comes to fetch a thing of
        // its kind; then, holding it.
        [
            format!(
                r#"(when: Appears(component: "Errand", is: [("step", {FETCH})], via: [("Errand", "item", [("Stack", [("kind", {kind})])])]), then: [Say(text: "Going to fetch\n{}", seconds: 2.5)])"#,
                named(kind)
            ),
            format!(
                r#"(when: Appears(component: "Stack", is: [("kind", {kind})], also: [("Attached", [("how", {HELD})])]), then: [Say(text: "Picked up\n{}{many}", seconds: 2.5)])"#,
                named(kind)
            ),
        ]
    })
    .collect();
    watches.push(format!(
        r#"(when: Appears(component: "Mind", is: [("task", {}), ("working", 1)]), then: [Say(text: "Crafting\n{}", seconds: 1.0, lasting: true)])"#,
        word("tasks", "craft"),
        named(makes)
    ));
    watches.push(format!(
        r#"(when: Appears(component: "Stack", is: [("kind", {makes})]), then: [Say(text: "{} made!", seconds: 3.0), Pause(seconds: 3.0)])"#,
        cap(&named(makes))
    ));
    format!("[{}]", watches.join(", "))
}

/// `text` with its first letter a capital.
fn cap(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The recipe's scene: its workshop, its makings, the dwarf of its trade,
/// and what it makes asked for.
fn demonstration(base: &Scene, recipe: &[u32], names: &[String]) -> Scene {
    let (at, makes, role) = (recipe[1], recipe[8], recipe[13]);
    // With a belt, or its log would be made one first (D-516).
    let mut scene = base
        .clone()
        .work_belt("belt", "dwarf-0")
        .with("workshop-0", "Workshop", "number", &format!("Int({at})"))
        .with(
            "dwarf-0",
            "Role",
            "held",
            &format!("Int({})", 1_u32 << role),
        );
    for (making, (kind, count)) in [
        (recipe[2], recipe[3]),
        (recipe[4], recipe[5]),
        (recipe[6], recipe[7]),
    ]
    .into_iter()
    .filter(|&(_, count)| count > 0)
    .enumerate()
    {
        // A thing worn or slept in, in the workshop's store: on the
        // stockpile it would be worn, or slept in where it lay.
        let name = &names[kind as usize];
        let line = base.line(&format!("kind-{name}"));
        // So is a bar to mint: nobody is sent to fetch one, and a smith
        // gathers it only as it comes by it.
        let minted = names[makes as usize] == "coin";
        if minted || line.contains(r#""Garb": {"#) || line.contains(r#""Bed": {"#) {
            scene = scene.work_stack(&format!("making-{making}"), name, count, "workshop-0");
            continue;
        }
        // Each kind on a stockpile of its own, apart from the others: the
        // dwarf walks to fetch each in turn (D-378).
        let (x, y) = PILES[making];
        scene = scene.work_add(&format!(
            r#"(id: "making-{making}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({kind}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ));
        scene = scene.work_add(&format!(
            r#"(id: "pile-{making}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int({PILE_MARK}), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
        ));
    }
    // A bin or a barrel is made for a stockpile's tile in use without one
    // (D-493): a thing of a sort it is for on one kept for that.
    let stowed = match names[makes as usize].as_str() {
        "bin" => Some("sandstone"),
        "drinks-barrel" => Some("ale"),
        _ => None,
    };
    if let Some(name) = stowed {
        let line = base.line(&format!("kind-{name}"));
        let of = line.split(r#""Sort": {"number": Int("#).nth(1).unwrap();
        let sort: u32 = of.split(')').next().unwrap().parse().unwrap();
        let kind = kind_number(name);
        let (x, y) = PILES[2];
        scene = scene
            .work_add(&format!(
                r#"(id: "stocked", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({kind}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
            ))
            .work_add(&format!(
                r#"(id: "stockpile", at: ({x}, {y}), components: {{"Mark": {{"kind": Int({PILE_MARK}), "what": Int({})}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#,
                sort + 1
            ));
    }
    // The plan active, so that a crafter opens no way down: with none,
    // the one dwarf would, and mine before it fetched (D-378).
    scene = Scene(scene.0.replacen(
        r#"(id: "plan", components: {"Plan": {}}),"#,
        r#"(id: "plan", components: {"Plan": {"active": Bool(true)}}),"#,
        1,
    ));
    // Its water in a flask, not a skin: one carrying a thing has enough of it
    // to make another; and with none it would fetch one first (D-516).
    if names[makes as usize] == "waterskin" {
        let flask = format!("Int({})", kind_number("wooden-flask"));
        scene = scene.with("waterskin-0", "Stack", "kind", &flask);
    }
    scene.work_add(&format!(
        r#"(id: "asked", components: {{"Heard": {{"who": Signal(Entity("dwarf-0")), "speaker": Signal(Entity("dwarf-0")), "topic": Int({WANT_TOPIC}), "about": Signal(Entity("kind-{}")), "x": Int(0), "y": Int(0), "z": Int(0), "feeling": Int(10), "said": Int(0)}}}}),"#,
        names[makes as usize]
    ))
}

/// How many of `kind` there are.
fn held(world: &World, kind: u32) -> u32 {
    values(world, "Stack")
        .iter()
        .filter(|(_, stack)| stack[0] == kind)
        .map(|(_, stack)| stack[1])
        .sum()
}

/// Long enough for the heaviest makings, fetched a load at a time.
const MOST_TICKS: u64 = 3600;

#[test]
#[ignore = "slow: two minutes; run with the slow tests in `xtask check`, and recorded by `xtask pages`"]
fn every_recipe_is_made_by_a_dwarf_of_its_trade() {
    // D-376: each recipe, but the ways apart and the mending, in a scene
    // of its own; the thing it makes is made.
    let base = Scene::new("recipe");
    let names = kind_names();
    let recipes: Vec<Vec<u32>> = values(&base.start(None).0, "Recipe")
        .into_iter()
        .map(|(_, recipe)| recipe)
        .filter(|recipe| recipe[19] == 0 && recipe[14] == 0)
        .collect();
    let mut unmade = Vec::new();
    for recipe in &recipes {
        let scene = demonstration(&base, recipe, &names);
        let makes = recipe[8];
        record::watching(&watches(recipe, &names));
        // The count at the start, read on the first look, so that the
        // demonstration is the scene's one recording.
        let before = std::cell::Cell::new(None);
        let (_, made) = scene.play_until(MOST_TICKS, |world| {
            let now = held(world, makes);
            let start = before.get().unwrap_or(now);
            before.set(Some(start));
            now > start
        });
        if !made {
            unmade.push(names[makes as usize].clone());
        }
    }
    assert!(
        unmade.is_empty(),
        "{} of {} unmade: {unmade:?}",
        unmade.len(),
        recipes.len()
    );
}

#[test]
fn a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop() {
    // D-378: the first recipe's demonstration, its first making owned,
    // not the dwarf's: a thing owned on the stockpile is no load to haul
    // into the workshop's store, asked for or not.
    let base = Scene::new("recipe");
    let names = kind_names();
    let recipe: Vec<u32> = values(&base.start(None).0, "Recipe")
        .into_iter()
        .map(|(_, recipe)| recipe)
        .find(|recipe| recipe[19] == 0 && recipe[14] == 0)
        .unwrap();
    let making = format!("making-{}", 0);
    let scene = demonstration(&base, &recipe, &names);
    let owned = scene.line(&making).replacen(
        r#""Stack": {"#,
        r#""Owner": {"by": Signal(Entity("workshop-0"))}, "Stack": {"#,
        1,
    );
    let owned = Scene(scene.0.replacen(scene.line(&making), &owned, 1));
    // Whether it is ever in the workshop's store, at any tick of the first
    // 300: its maker takes it out to make the thing, so a look at the end
    // alone could not tell.
    let hauled = |scene: &Scene| {
        let workshop = scene.slot("workshop-0");
        scene
            .play_until(300, |world| {
                value(world, "Attached", scene.slot(&making))
                    .is_some_and(|link| link[0] == workshop)
            })
            .1
    };
    assert!(
        hauled(&scene),
        "not owned, it is hauled in: the scene is as it should be"
    );
    assert!(!hauled(&owned), "owned, hauled to the workshop");
}

#[test]
fn two_smiths_wanting_a_mug_made_at_one_anvil_take_turns() {
    // D-406: two smiths by one anvil, a pewter bar for each in its store,
    // each wanting a pewter mug: at no tick are both at work at the anvil,
    // and both mugs are made, one after the other. Before, both crafted at
    // it at once.
    let names = kind_names();
    let number = |name: &str| names.iter().position(|kind| kind == name).unwrap();
    let mug = number("pewter-mug") as u32;
    let mut scene = Scene::new("recipe-pair").work_stack("bars", "pewter-bar", 2, "workshop-1");
    for dwarf in ["dwarf-0", "dwarf-1"] {
        scene = scene.work_add(&format!(
            r#"(id: "asked-{dwarf}", components: {{"Heard": {{"who": Signal(Entity("{dwarf}")), "speaker": Signal(Entity("{dwarf}")), "topic": Int({WANT_TOPIC}), "about": Signal(Entity("kind-pewter-mug")), "x": Int(0), "y": Int(0), "z": Int(0), "feeling": Int(10), "said": Int(0)}}}}),"#
        ));
    }
    let craft = word("tasks", "craft");
    let most = std::cell::Cell::new(0);
    let (_, made) = scene.play_until(MOST_TICKS, |world| {
        let at_work = values(world, "Mind")
            .iter()
            .filter(|(_, mind)| mind[0] == craft && mind[1] == 1)
            .count();
        most.set(most.get().max(at_work));
        held(world, mug) >= 2
    });
    assert!(made, "both mugs made");
    assert_eq!(most.get(), 1, "one at work at the anvil at a time");
}
