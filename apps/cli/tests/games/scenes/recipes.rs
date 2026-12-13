//! Each recipe of the catalogue made, in a scene of its own (D-376): the
//! recipe's workshop, its makings in the workshop's store, a dwarf of its
//! trade beside it, and the thing it makes asked for, heard by the dwarf.
//! Recorded, each play is the recipe's demonstration, watched from the
//! wiki's page of what it makes.

use super::*;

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

/// The recipe's scene: its workshop, its makings, the dwarf of its trade,
/// and what it makes asked for.
fn demonstration(base: &Scene, recipe: &[u32], names: &[String]) -> Scene {
    let (at, makes, role) = (recipe[1], recipe[8], recipe[13]);
    let mut scene = base
        .clone()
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
        scene = scene.work_stack(
            &format!("making-{making}"),
            &names[kind as usize],
            count,
            "workshop-0",
        );
    }
    // Its own waterskin set down in the store: one carrying a thing has
    // enough of it to make another.
    if names[makes as usize] == "waterskin" {
        scene = scene.with(
            "waterskin-0",
            "Attached",
            "to",
            r#"Signal(Entity("workshop-0"))"#,
        );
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

#[test]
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
        // The count at the start, read on the first look, so that the
        // demonstration is the scene's one recording.
        let before = std::cell::Cell::new(None);
        let (_, made) = scene.play_until(1800, |world| {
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
