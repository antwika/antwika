//! Things the colony has no more use for, taken apart for what they
//! were made of (D-163).

use super::*;

impl Scene {
    /// The scene with `count` of the catalogue's `kind`, `id`, lying
    /// loose at `(x, y)`.
    fn apart_lying(self, id: &str, kind: &str, count: u32, (x, y): (i32, i32)) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        ))
    }
}

/// How many things of `kind` there are, wherever they are.
fn apart_count(world: &World, kind: &str) -> u32 {
    values(world, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == kind_number(kind))
        .map(|(_, stack)| stack[1])
        .sum()
}

#[test]
fn a_smith_takes_a_spare_cauldron_apart_for_the_chain_a_bell_wants() {
    // A smith by its anvil with a cauldron in its pack that nothing wants,
    // and, for the bell the anvil makes, bronze in its store; the
    // statuettes it would make of the bronze else lie about already.
    let spare = Scene::new("mend")
        .work_stack("cauldron", "iron-cauldron", 1, "backpack-0")
        .apart_lying("statuettes", "bronze-statuette", 2, (4, 0));
    let wanting = spare
        .clone()
        .work_stack("bronze", "bronze-bar", 4, "workshop-1");
    let (world, apart) = wanting.play_until(600, |world| apart_count(world, "iron-cauldron") == 0);
    assert!(apart, "taken apart");
    // Its chain, whole, for the bell, if not in it already; its body as
    // three of its four bars' iron, as scrap.
    let chained = apart_count(&world, "iron-chain") + apart_count(&world, "bronze-bell");
    assert_eq!((chained, apart_count(&world, "iron-scrap")), (1, 3));
    // Without the bronze, the bell is not to be made, the chain not
    // wanted, and the cauldron kept.
    assert_eq!(apart_count(&spare.play(600), "iron-cauldron"), 1);
}

#[test]
fn a_smith_takes_apart_a_cauldron_with_water_in_it_and_spills_the_water() {
    // As above, the bronze in the store wanting the cauldron's chain, but
    // the cauldron holds water. D-214 kept such a cauldron, for taken
    // apart its water left the world and the run stopped on the broken
    // count of water. By the owner's choice (D-216) it is taken apart all
    // the same, and its water spills where the smith works, a puddle on
    // the floor; the engine's count of water holds every tick.
    let wanting = Scene::new("mend")
        .work_stack("cauldron", "iron-cauldron", 1, "backpack-0")
        .apart_lying("statuettes", "bronze-statuette", 2, (4, 0))
        .work_stack("bronze", "bronze-bar", 4, "workshop-1");
    let line = wanting.line("cauldron").to_string();
    let full = line.replacen(
        r#""Attached""#,
        r#""Water": {"amount": Int(200), "most": Int(1000)}, "Attached""#,
        1,
    );
    let full = Scene(wanting.0.replacen(&line, &full, 1));
    let (world, apart) = full.play_until(600, |world| apart_count(world, "iron-cauldron") == 0);
    assert!(apart, "taken apart");
    // All of its water lies where the smith stood, less what dried.
    let lying: u32 = values(&world, "Puddle")
        .into_iter()
        .filter_map(|(slot, _)| value(&world, "Water", slot))
        .map(|water| water[0])
        .sum();
    assert!((190..=200).contains(&lying), "{lying} spilled");
}

#[test]
fn a_handle_comes_out_of_a_worn_pick_as_worn_as_it_and_a_fifth_of_its_life_more() {
    // A smith with a spare pick in its pack worn half through, besides the
    // one it digs with, and, for the ceremonial axe the anvil makes,
    // bright steel and gold leaf in its store: the axe wants a handle.
    let scene = Scene::new("mend")
        .work_stack("spare", "pick", 1, "backpack-0")
        .wear_worn("spare", 600)
        .work_stack("steel", "bright-steel-bar", 2, "workshop-1")
        .work_stack("leaf", "gold-leaf", 2, "workshop-1");
    let handle = |world: &World| {
        values(world, "Stack")
            .into_iter()
            .find(|(_, stack)| stack[0] == kind_number("tool-handle"))
            .map(|(slot, _)| value(world, "Wear", slot).map_or(0, |wear| wear[0]))
    };
    let (world, apart) = scene.play_until(600, |world| handle(world).is_some());
    assert!(apart, "taken apart");
    // Half its life, of its 1,000, and the fifth taking it out costs.
    assert_eq!(handle(&world), Some(700));
    // The spare is the one taken apart; the one it digs with it keeps.
    assert_eq!(apart_count(&world, "pick"), 1);
    assert_eq!(
        value(&world, "Stack", scene.slot("pick-0")).map(|stack| stack[0]),
        Some(kind_number("pick"))
    );
}

#[test]
fn a_smith_takes_a_spare_hammer_apart_and_keeps_the_best_it_works_with() {
    // As above, for a handle; of two hammers, the slower goes (D-203). It is at the
    // toolmaker's bench, the twenty-first, that they come apart.
    const TOOLMAKERS: u32 = 21;
    let scene = Scene::new("mend")
        .work_stack("better", "steel-hammer", 1, "backpack-0")
        .work_stack("spare", "iron-hammer", 1, "backpack-0")
        .work_stack("steel", "bright-steel-bar", 2, "workshop-1")
        .work_stack("leaf", "gold-leaf", 2, "workshop-1")
        .work_add(&format!(
            r#"(id: "bench", at: (19, 12), components: {{"Workshop": {{"number": Int({TOOLMAKERS})}}, "Container": {{"capacity": Int(100)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ));
    let (world, apart) = scene.play_until(900, |world| apart_count(world, "iron-hammer") == 0);
    assert!(apart, "taken apart");
    assert_eq!(apart_count(&world, "steel-hammer"), 1);
}

#[test]
fn a_smith_never_takes_apart_the_pick_it_digs_with() {
    // As above, with no spare: the smith's own pick hangs from its belt,
    // a worn container as a pack is. It keeps it, as it keeps the best
    // tool it works with (D-203); a spare one in its pack it takes apart
    // for the handle. Before, a pick was no tool, and every founder's
    // pick hung from its belt was taken apart at the anvil for a handle
    // within two minutes, the colony left digging by hand.
    let scene = Scene::new("mend")
        .work_belt("belt", "dwarf-0")
        .work_stack("steel", "bright-steel-bar", 2, "workshop-1")
        .work_stack("leaf", "gold-leaf", 2, "workshop-1");
    let pick = scene.line("pick-0").to_string();
    let hung = pick.replacen(
        r#""Attached": {"to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)}"#,
        &format!(r#""Attached": {{"to": Signal(Entity("belt")), "how": Int({INSIDE})}}"#),
        1,
    );
    let scene = Scene(scene.0.replacen(&pick, &hung, 1));
    let picks = |scene: &Scene| apart_count(&scene.play(600), "pick");
    assert_eq!(picks(&scene), 1, "its own kept");
    let spare = scene.clone().work_stack("spare", "pick", 1, "backpack-0");
    assert_eq!(picks(&spare), 1, "the spare taken apart");
}

#[test]
fn a_pick_made_with_a_worn_handle_is_made_as_worn() {
    // A smith with the makings of a bright steel pick, faster than its
    // own, of a handle worn a quarter through.
    let scene = Scene::new("mend")
        .work_stack("steel", "bright-steel-bar", 2, "backpack-0")
        .work_stack("handle", "tool-handle", 1, "backpack-0")
        .wear_worn("handle", 250);
    let made = |world: &World| {
        values(world, "Stack")
            .into_iter()
            .find(|(_, stack)| stack[0] == kind_number("bright-steel-pick"))
            .map(|(slot, _)| value(world, "Wear", slot).map_or(0, |wear| wear[0]))
    };
    let (world, done) = scene.play_until(600, |world| made(world).is_some());
    assert!(done, "made");
    // A quarter of its 3,000 ticks' life.
    assert_eq!(made(&world), Some(750));
}

#[test]
fn an_alloy_parts_only_by_chemistry() {
    // The world's recipes, each a Recipe: what it takes first and second,
    // what it makes, and whether it takes apart.
    let world = Scene::new("mend").play(0);
    let apart: Vec<(u32, u32, u32)> = values(&world, "Recipe")
        .into_iter()
        .filter(|(_, recipe)| recipe[19] == 1)
        .map(|(_, recipe)| (recipe[2], recipe[4], recipe[8]))
        .collect();
    // Electrum with salt, for its gold.
    let electrum = (
        kind_number("electrum-bar"),
        kind_number("salt"),
        kind_number("gold-bar"),
    );
    assert!(apart.contains(&electrum));
    // Bronze, pewter and steel never.
    for alloy in ["bronze-bar", "pewter-bar", "steel-bar", "bright-steel-bar"] {
        assert!(
            apart.iter().all(|&(takes, ..)| takes != kind_number(alloy)),
            "{alloy}"
        );
    }
}

#[test]
fn a_smith_parts_brass_in_the_smelters_fire_for_its_copper() {
    // A smith between an anvil and a smelter, with a handle for a copper
    // pick, faster than its own, but no copper: brass and coal in the
    // smelter's store, and the candlesticks it would make of the brass
    // lying about already.
    let scene = Scene::new("apart")
        .work_stack("handle", "tool-handle", 1, "backpack-0")
        .work_stack("brass", "brass-bar", 3, "workshop-7")
        .work_stack("coal", "coal", 2, "workshop-7")
        .apart_lying("candlesticks", "brass-candlestick", 2, (4, 0));
    let (world, parted) = scene.play_until(600, |world| apart_count(world, "copper-bar") > 0);
    assert!(parted, "parted");
    // Three bars of brass, two of them copper, give one: the zinc boiled
    // away, and some of the copper with it.
    assert_eq!(
        (
            apart_count(&world, "brass-bar"),
            apart_count(&world, "copper-bar")
        ),
        (0, 1)
    );
}
