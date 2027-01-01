//! The colony's market (D-138): a dwarf keeps the stall, a dwarf buys
//! what it wants from it, a ware fetches less the more of its kind the
//! trader holds, and the caravan carries off what it holds too many of.

use super::*;

/// The coins inside `container`.
fn coins_in(world: &World, container: u32) -> u32 {
    values(world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind_number("coin")
                && value(world, "Attached", *slot).is_some_and(|link| link[0] == container)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}

/// How many things of `kind` are inside `container`.
fn held_in(world: &World, container: u32, kind: u32) -> u32 {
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
fn a_dwarf_buys_a_better_pick_from_the_trader_who_keeps_the_stall() {
    // A steel pick in the till; the miner's own is plain. A steel pick
    // is given no worth, so it is worth a coin, the least (D-285), and
    // the trader asks two for it.
    let scene = Scene::new("trade").work_stack("ware", "steel-pick", 1, "till");
    let world = scene.play(1200);
    let till = scene.slot("till");
    let pick = value(&world, "Attached", scene.slot("ware")).unwrap();
    assert_ne!(pick[0], till, "out of the till");
    // More than there was: two for it, less what it gave for stones, and what the
    // miner had its drinks for.
    assert!(coins_in(&world, till) > 60, "paid for");
}

#[test]
fn a_ware_fetches_less_the_more_of_its_kind_the_trader_holds() {
    // The miner with a cut gem, worth 8, in its pack; the trader with
    // none of them, and with four, a glut, which halves what it pays.
    let scene = Scene::new("trade").work_stack("gem", "cut-gem", 1, "backpack-1");
    let fetched = |scene: &Scene| {
        // Before it is hungry, and buys itself a meal.
        let world = scene.play(800);
        coins_in(&world, scene.slot("backpack-1")) - 10
    };
    assert_eq!(fetched(&scene), 8);
    assert_eq!(
        fetched(&scene.clone().work_stack("gems", "cut-gem", 4, "till")),
        4
    );
}

#[test]
fn the_caravan_carries_off_what_the_trader_holds_past_a_glut() {
    // Six cut gems in the till, more than the glut of four: the caravan
    // that brings meals, every 600 ticks, takes one away; never coins.
    let scene = Scene::new("trade").work_stack("gems", "cut-gem", 6, "till");
    let world = scene.play(700);
    let till = scene.slot("till");
    assert_eq!(held_in(&world, till, 15), 5);
    // One paid for a stone the miner dug.
    assert_eq!(coins_in(&world, till), 59);
}

#[test]
fn a_smith_buys_a_hammer_for_its_anvil_and_puts_it_in_its_pack() {
    // The miner a smith, and a bronze hammer, a tool for the anvil, in
    // the till: faster than its bare hands at its work, it buys it.
    let first = Scene::new("trade");
    let scene = first
        .clone()
        .with(
            "dwarf-1",
            "Role",
            "held",
            &format!("Int({})", 1 << word("roles", "smith")),
        )
        .work_stack("ware", "bronze-hammer", 1, "till");
    let world = scene.play(1200);
    let packed = value(&world, "Attached", scene.slot("ware")).unwrap();
    assert_eq!(packed[0], scene.slot("backpack-1"));
}

#[test]
fn a_smith_buys_a_hammer_a_miner_offers_and_they_trade_hand_to_hand() {
    // A miner with a bronze hammer it has no use for in its pack, and a
    // smith, whose anvil work it would speed (D-139): the miner offers
    // it aloud, the smith wants one; they meet at a price, the smith pays
    // into the miner's purse, and the miner hands it over.
    let first = Scene::new("barter");
    let scene = first
        .clone()
        .work_stack("hammer", "bronze-hammer", 1, "backpack-0");
    // Looked at before either spends its coins on something else.
    let world = scene.play(400);
    let root = |mut at: u32| {
        while let Some(link) = value(&world, "Attached", at).filter(|link| link[2] != 0) {
            at = link[0];
        }
        at
    };
    assert_eq!(root(scene.slot("hammer")), scene.slot("dwarf-1"));
    let (seller, buyer) = (
        coins_in(&world, scene.slot("backpack-0")),
        coins_in(&world, scene.slot("backpack-1")),
    );
    assert!(
        seller > 10 && buyer < 10 && seller + buyer == 20,
        "{seller}, {buyer}"
    );
}

#[test]
fn a_trader_with_no_room_for_its_pick_sets_it_down_to_serve_and_never_sells_it() {
    // The trader's pack full, so its pick stays in hand on its way to the
    // stall; a steel pick in the till for the miner.
    let scene = [
        ("stone", "stones"),
        ("ore", "ore"),
        ("stone-block", "blocks"),
        ("rough-gem", "gems"),
    ]
    .into_iter()
    .fold(Scene::new("trade"), |scene, (kind, id)| {
        scene.work_stack(id, kind, 1, "backpack-0")
    })
    .work_stack("ware", "steel-pick", 1, "till");
    let world = scene.play(1200);
    let pick = value(&world, "Attached", scene.slot("pick-0")).unwrap();
    assert_eq!(pick[2], 0, "set down");
    let till = scene.slot("till");
    assert_ne!(
        value(&world, "Attached", scene.slot("ware")).unwrap()[0],
        till,
        "sold"
    );
    assert_eq!(held_in(&world, till, 2), 0, "its own not in the till");
    // With a belt, it hangs its pick from that instead (D-151), and sells
    // it no more.
    let belted = scene.clone().work_belt("belt", "dwarf-0");
    let world = belted.play(1200);
    let pick = value(&world, "Attached", belted.slot("pick-0")).unwrap();
    assert_eq!((pick[0], pick[2]), (belted.slot("belt"), 3), "on its belt");
    assert_eq!(held_in(&world, till, 2), 0, "its own not in the till");
}

#[test]
fn a_smith_pays_for_a_hammer_with_stone_the_mason_wants() {
    // A mason by its bench, short of stone, with a bronze hammer it has
    // no use for; a smith, whose anvil work the hammer would speed, with
    // stones it has no use for. Each gains: the smith pays for the hammer
    // with stone, which the mason values more than the hammer, coins
    // making up any difference (D-140, D-141). Limestone in the bench's
    // store for the mason to dress: at work there, it holds the bench
    // (D-406). Without, the smith took the bench and dressed its stones
    // itself before it dealt.
    let first = Scene::new("swap");
    let scene = first
        .clone()
        .work_stack("hammer", "bronze-hammer", 1, "backpack-0")
        .work_stack("stones", "stone", 3, "backpack-1")
        .work_stack("limestone", "limestone", 3, "workshop-2");
    // Paid in goods: a dealer sets out to fetch the hammer or the stones.
    let (hammer, stones) = (scene.slot("hammer"), scene.slot("stones"));
    let dealers = [scene.slot("dwarf-0"), scene.slot("dwarf-1")];
    let deal = word("tasks", "deal");
    let (_, in_goods) = scene.play_until(600, |world| {
        dealers.iter().any(|&dwarf| {
            value(world, "Mind", dwarf).is_some_and(|mind| mind[0] == deal)
                && value(world, "Errand", dwarf).is_some_and(|errand| {
                    errand[0] == 1 && (errand[1] == hammer || errand[1] == stones)
                })
        })
    });
    assert!(in_goods, "paid in goods");
    // The moment they have swapped: the hammer the smith's, its stones
    // the mason's; trades after may move the stones on.
    let root = |world: &World, mut at: u32| {
        while let Some(link) = value(world, "Attached", at).filter(|link| link[2] != 0) {
            at = link[0];
        }
        at
    };
    let (smith, hammer, stones) = (
        scene.slot("dwarf-1"),
        scene.slot("hammer"),
        scene.slot("stones"),
    );
    let (world, swapped) = scene.play_until(1800, |world| {
        root(world, hammer) == smith && root(world, stones) != smith
    });
    assert!(swapped, "the hammer the smith's, its stones the mason's");
    let (mason, smith) = (
        coins_in(&world, scene.slot("backpack-0")),
        coins_in(&world, scene.slot("backpack-1")),
    );
    assert_eq!(mason + smith, 20, "coins only change hands");
}

#[test]
fn a_dwarf_never_offers_what_another_owns() {
    // A miner with a bronze hammer in its pack, which the smith would buy.
    let hammer = |owner: &str| {
        format!(
            r#"(id: "hammer", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, {owner}"Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("bronze-hammer")
        )
    };
    // Offered at some tick of the first sixty: once said at once, as one
    // that never spoke has long been silent (D-409), it may be sold by then.
    let offer = |scene: &Scene| {
        let (dwarf, hammer) = (scene.slot("dwarf-0"), scene.slot("hammer"));
        scene
            .play_until(60, |world| {
                value(world, "Barter", dwarf).unwrap()[0] == hammer
            })
            .1
    };
    // A: owned by none, it offers it.
    assert!(offer(&Scene::new("barter").work_add(&hammer(""))));
    // B: the colony's, in its keeping, it does not (D-179).
    let colonys = hammer(r#""Owner": {"by": Signal(Entity("colony"))}, "#);
    assert!(!offer(&Scene::new("barter").work_add(&colonys)));
}

#[test]
fn a_buyer_paid_up_is_freed_when_its_seller_is_on_another_level() {
    // The smith has paid the miner two coins for a bronze hammer in the
    // miner's pack, and waits for it (D-139, D-174).
    let hammer = format!(
        r#"(id: "hammer", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("bronze-hammer")
    );
    let base = Scene::new("deal-apart").work_add(&hammer);
    let line = base.line("dwarf-1").to_string();
    let paid = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        &format!(
            r#""Mind": {{"task": Int({}), "paid": Int(2), "price": Int(2), "aid": Signal(Entity("hammer"))"#,
            word("tasks", "deal")
        ),
        1,
    );
    let scene = Scene(base.0.replacen(&line, &paid, 1));
    let after = |scene: &Scene| {
        let world = scene.play(120);
        let task = value(&world, "Mind", scene.slot("dwarf-1")).unwrap()[0];
        let hammer = value(&world, "Attached", scene.slot("hammer")).unwrap()[0];
        (
            task == word("tasks", "deal"),
            hammer == scene.slot("backpack-1"),
        )
    };
    // A: the miner beside it: it is handed the hammer.
    assert_eq!(after(&scene), (false, true));
    // B: the miner on the level below, which it cannot reach: it is not
    // held to the deal, and turns to other things (D-179). Before, it
    // waited there until it died of thirst.
    assert_eq!(after(&scene.work_on_level("dwarf-0", 1)), (false, false));
}

#[test]
fn a_buyer_whose_pack_is_full_is_handed_its_ware_into_a_free_hand() {
    // As above, the smith paid up for the miner's hammer beside it, but
    // its pack is full: coins, a waterskin and four stacks of other
    // things. The hammer goes into a hand of its that holds nothing, and
    // the deal is done (D-187); what it then does with it is its own. Before, the miner put it to a pack it
    // could not go into, and the smith, held to the deal, waited for it
    // until it starved.
    let hammer = format!(
        r#"(id: "hammer", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("bronze-hammer")
    );
    let base = Scene::new("deal-apart")
        .work_add(&hammer)
        .work_stack("stone", "stone", 1, "backpack-1")
        .work_stack("coal", "coal", 1, "backpack-1")
        .work_stack("ore", "zinc-ore", 1, "backpack-1")
        .work_stack("scrap", "iron-scrap", 1, "backpack-1");
    let line = base.line("dwarf-1").to_string();
    let paid = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        &format!(
            r#""Mind": {{"task": Int({}), "paid": Int(2), "price": Int(2), "aid": Signal(Entity("hammer"))"#,
            word("tasks", "deal")
        ),
        1,
    );
    let scene = Scene(base.0.replacen(&line, &paid, 1));
    let hands = [scene.slot("dwarf-1-hand-0"), scene.slot("dwarf-1-hand-1")];
    let (_, handed) = scene.play_until(120, |world| {
        value(world, "Attached", scene.slot("hammer")).is_some_and(|link| hands.contains(&link[0]))
    });
    assert!(handed);
}

#[test]
fn a_miner_by_the_stall_sells_not_its_own_pick() {
    // Every thing is worth a coin at least (D-285), a plain pick too: the
    // miner, gone to the stall to sell a cut gem, keeps its pick, which it
    // digs with, out of the till. Before the floor the pick fetched nothing and was never sold;
    // with it, and before what a dwarf keeps by it was kept from sale,
    // it was put in the till.
    let scene = Scene::new("trade").work_stack("gem", "cut-gem", 1, "backpack-1");
    let world = scene.play(1200);
    let pick = value(&world, "Attached", scene.slot("pick-1")).unwrap();
    assert_ne!(pick[0], scene.slot("till"));
}
