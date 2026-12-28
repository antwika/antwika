//! Leisure: work wears dwarves down, and they unwind (D-143).

use super::*;

/// Two dwarves in a hall with the whole catalogue, both worn down, the
/// first with `pastime` in its pack, if any, and `more` besides.
fn worn_down(pastime: Option<&str>, more: Option<&str>) -> Scene {
    let mut scene = Scene::new("decor")
        .with("dwarf-0", "Leisure", "amount", "Int(0)")
        .with("dwarf-1", "Leisure", "amount", "Int(0)");
    if let Some(name) = pastime {
        scene = scene.work_stack("pastime", name, 1, "backpack-0");
    }
    if let Some(name) = more {
        scene = scene.work_add(&format!(
            r#"(id: "statue", at: (16, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(name)
        ));
    }
    scene
}

/// How unwound `dwarf` is after `ticks`.
fn unwound(scene: &Scene, dwarf: &str, ticks: u64) -> u32 {
    value(&scene.play(ticks), "Leisure", scene.slot(dwarf)).unwrap()[0]
}

#[test]
fn a_worn_down_dwarf_plays_the_flute_it_carries() {
    let plain = worn_down(None, None);
    let flute = worn_down(Some("stalk-flute"), None);
    assert!(unwound(&flute, "dwarf-0", 600) > unwound(&plain, "dwarf-0", 600));
}

#[test]
fn a_worn_down_dwarf_with_cards_plays_with_its_friend_and_both_unwind_and_warm() {
    let plain = worn_down(None, None);
    let cards = worn_down(Some("playing-cards"), None);
    assert!(unwound(&cards, "dwarf-1", 900) > unwound(&plain, "dwarf-1", 900));
    let warmth = |scene: &Scene| {
        let world = scene.play(900);
        values(&world, "Regard")
            .into_iter()
            .filter(|(_, regard)| {
                regard[0] == scene.slot("dwarf-0") && regard[2] == scene.slot("dwarf-1")
            })
            .map(|(_, regard)| regard[4].cast_signed())
            .sum::<i32>()
    };
    assert!(warmth(&cards) > warmth(&plain));
}

#[test]
fn a_worn_down_dwarf_admires_decor_lying_on_its_level() {
    let plain = worn_down(None, None);
    let statue = worn_down(None, Some("marble-statue"));
    assert!(unwound(&statue, "dwarf-0", 600) > unwound(&plain, "dwarf-0", 600));
}

#[test]
fn music_cheers_and_unwinds_whoever_is_in_earshot() {
    // A miner and a smith five tiles apart, both worn down, the miner
    // with a flute.
    let first = Scene::new("barter");
    let plain = first
        .clone()
        .with("dwarf-0", "Leisure", "amount", "Int(0)")
        .with("dwarf-1", "Leisure", "amount", "Int(0)");
    let played = plain
        .clone()
        .work_stack("flute", "stalk-flute", 1, "backpack-0");
    assert!(unwound(&played, "dwarf-1", 300) > unwound(&plain, "dwarf-1", 300));
}

#[test]
fn a_worn_down_dwarf_passes_the_time_with_a_puzzle_box_alone() {
    let plain = worn_down(None, None);
    let puzzle = worn_down(Some("puzzle-box"), None);
    assert!(unwound(&puzzle, "dwarf-0", 600) > unwound(&plain, "dwarf-0", 600));
}

#[test]
fn a_dwarf_sentenced_to_work_off_its_debt_takes_no_leisure() {
    // The worn-down dwarf with its flute, sentenced to work off a debt: it
    // plays no more than one without a flute (D-330).
    let plain = worn_down(None, None);
    let sentenced = worn_down(Some("stalk-flute"), None).with(
        "dwarf-0",
        "Account",
        "balance",
        r#"Int(-50), "sentence": Int(1)"#,
    );
    assert!(unwound(&sentenced, "dwarf-0", 600) <= unwound(&plain, "dwarf-0", 600));
}

#[test]
fn a_worn_down_dwarf_asks_for_a_pastime_before_a_better_tool() {
    // A carpenter by its bench and the mason's, worn down, nothing in its
    // pack to pass the time with, a flute lying in the hall and a joiner's
    // mallet, a tool of its bench it lacks: what it asks for aloud is the
    // flute, before the mallet (D-345).
    let lying = |id: &str, kind: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let scene = Scene::new("supply")
        .with("dwarf-0", "Leisure", "amount", "Int(0)")
        .work_add(&lying("flute", "stalk-flute", (20, 11)))
        .work_add(&lying("mallet", "joiners-mallet", (19, 11)));
    let want = value(&scene.play(30), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    assert_eq!(want, kind_number("stalk-flute"));
}

#[test]
fn a_worn_down_dwarf_of_any_trade_with_no_pick_asks_for_one_first() {
    // As above, its pick worn through and a stone pick lying too: a
    // carpenter mines as every dwarf does (D-150) and misses its pick
    // (D-262), so it asks for the pick before the flute (D-379), as a
    // miner did (D-345). Before, only a miner did, and a carpenter whose
    // picks wore through deep below asked for a pastime and missed its
    // pick for hours, its mood down to -339.
    let lying = |id: &str, kind: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let scene = Scene::new("supply")
        .with("dwarf-0", "Leisure", "amount", "Int(0)")
        .wear_worn("pick-0", 1200)
        .work_add(&lying("flute", "stalk-flute", (20, 11)))
        .work_add(&lying("stone-pick", "stone-pick", (19, 11)));
    let want = value(&scene.play(30), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    assert_eq!(want, kind_number("stone-pick"));
}

#[test]
fn a_dwarf_with_no_pick_asks_for_one_of_stone_it_could_dig_with_no_stone_lying() {
    // A carpenter by its bench, its pick worn through, two hafts in its
    // pack, no stone lying anywhere: a stone pick is one making away, of
    // stone it digs, and it asks for that (D-380). Before, what the rock
    // leaves counted only once dug, and a stone pick was out of reach.
    let scene = Scene::new("supply").wear_worn("pick-0", 1200).work_stack(
        "hafts",
        "wooden-haft",
        2,
        "backpack-0",
    );
    let want = value(&scene.play(30), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    assert_eq!(want, kind_number("stone-pick"));
}

#[test]
fn a_dwarf_whose_pick_is_gone_asks_for_another() {
    // A carpenter whose pick lies in another's pack, not where it last
    // saw it: a pick gone counts for none, and it asks for a pick, of
    // stone it could make (D-381). Before, it counted the pick it
    // remembered, asked for a tool of its trade, and searched where it
    // last saw it, missing it for hours.
    let scene = Scene::new("supply")
        .with(
            "pick-0",
            "Attached",
            "to",
            r#"Signal(Entity("backpack-1"))"#,
        )
        .with("pick-0", "Attached", "how", &format!("Int({INSIDE})"))
        .work_stack("hafts", "wooden-haft", 2, "backpack-0");
    let want = value(&scene.play(300), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    assert_eq!(want, kind_number("stone-pick"));
}

#[test]
fn a_dwarf_works_with_a_pick_that_lasts_before_one_worn_out() {
    // A carpenter whose iron pick, in its hand, is worn out, soon to go,
    // and with a stone-pick in its pack: it counts on the stone-pick, not
    // the worn one, and asks only for a faster one (D-393). Before, the faster pick
    // ranked first, worn out or not, so it counted as having none and
    // asked for a stone-pick, bidding for every one, as its fellows went
    // without and stole them.
    let scene = Scene::new("supply").work_stack("hafts", "wooden-haft", 2, "backpack-0");
    let line = scene.line("pick-0").to_string();
    let worn = line.replacen(
        r#""Stack": {"#,
        r#""Wear": {"used": Int(1100)}, "Stack": {"#,
        1,
    );
    assert_ne!(worn, line, "the pick worn");
    let worn = Scene(scene.0.replacen(&line, &worn, 1));
    let want = |scene: &Scene| value(&scene.play(300), "Barter", scene.slot("dwarf-0")).unwrap()[3];
    // Worn out, and nothing else: it asks for a pick.
    assert_eq!(want(&worn), kind_number("stone-pick"));
    // A stone-pick in its pack besides: it counts on that.
    let spare = worn.work_stack("spare", "stone-pick", 1, "backpack-0");
    // A stone-pick in its pack besides: it counts on that, and asks only
    // for a faster one, of iron; counting none, it asked for what makes
    // a pick.
    assert_eq!(want(&spare), kind_number("pick"));
}

#[test]
fn what_hangs_on_a_wall_is_looked_at_from_the_south_of_it() {
    // D-507: a plaque on the hall's north wall. Whoever unwinds at it stands
    // before its face.
    let plaque = format!(
        r#"(id: "plaque", at: (18, 10), components: {{"Stack": {{"kind": Int({kind}), "count": Int(1)}}, "Fitted": {{"fitting": Int(3), "kind": Int({kind}), "x": Int(18), "y": Int(10), "z": Int(0)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind = kind_number("carved-plaque")
    );
    let scene = Scene::new("decor")
        .work_add(&plaque)
        .with("dwarf-0", "Leisure", "amount", "Int(10)");
    let slot = scene.slot("dwarf-0");
    let unwinds = |world: &World| {
        let mind = value(world, "Mind", slot).unwrap();
        mind[0] == word("tasks", "unwind") && mind[1] == 1
    };
    let (world, done) = scene.play_until(900, unwinds);
    assert!(done, "it unwinds");
    assert_eq!(value(&world, "Walker", slot).unwrap()[..2], [18, 11]);
}
