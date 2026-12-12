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
