//! A dwarf's life and what goes on in its head: it grows old and is laid
//! to rest (D-523, D-524), courts whom it might have a child with (D-528)
//! and has thoughts of its own (D-527).

use super::minds::noted;
use super::*;

/// The scene with `dwarf` of its years, past which it dies on tick `dies`.
fn aged(scene: Scene, dwarf: &str, dies: u32) -> Scene {
    scene.with(dwarf, "Age", "born", "Int(-240000)").with(
        dwarf,
        "Age",
        "dies",
        &format!("Int({dies})"),
    )
}

#[test]
fn a_dwarf_whose_years_are_up_dies_of_old_age_and_is_laid_under_a_cairn() {
    // The mason eighty; its years are up at tick 60. The architect marks a
    // grave, the dead is drawn to it, and a cairn raised over it.
    let scene = aged(Scene::new("plan-pair").housed(2), "dwarf-1", 60).work_stack(
        "blocks",
        "stone-block",
        6,
        "workshop-2",
    );
    let old = scene.slot("dwarf-1");
    let world = scene.play(59);
    assert_eq!(value(&world, "Age", old).unwrap()[1], 80);
    assert!(!noted(&world, old, 23, 0), "alive still");
    let died = |world: &World| {
        let notes = values(world, "Note").into_iter();
        notes
            .filter(|(_, note)| note[0] == old && note[2] == 23)
            .count()
    };
    let world = scene.play(70);
    assert_eq!(died(&world), 1, "of old age, once");
    let (world, buried) = scene.play_until(4000, |world| value(world, "Buried", old).is_some());
    assert!(buried, "laid to rest");
    let cairn = values(&world, "Grave")
        .into_iter()
        .find(|(_, grave)| grave[0] == old)
        .unwrap()
        .0;
    let lies = value(&world, "Walker", old).unwrap()[..2].to_vec();
    let over = value(&world, "Tile", cairn).unwrap()[..2].to_vec();
    assert_eq!(lies, over, "under it");
}

/// The number of the thought `name` in `thoughts.ron`.
fn thought(name: &str) -> u32 {
    let path = "/../../packages/games/colony/data/content/thoughts.ron";
    let text = std::fs::read_to_string(format!("{}{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut names = text.lines().filter(|line| line.contains("(name: "));
    let at = names.position(|line| line.contains(&format!("\"{name}\"")));
    u32::try_from(at.unwrap()).unwrap()
}

#[test]
fn a_dwarf_thinks_now_and_then_of_what_is_on_its_mind() {
    // Two dwarves side by side, the first dry and fond of the second.
    let calm = Scene::new("minds-pair").minds_regard("dwarf-0", "dwarf-1", 500);
    let dry = calm.clone().with("dwarf-0", "Water", "amount", "Int(100)");
    let (first, second) = (calm.slot("dwarf-0"), calm.slot("dwarf-1"));
    let thinks = |scene: &Scene, ticks: u64| -> Vec<(u32, u32)> {
        let world = scene.play_with(ticks, &["muse"]);
        let all = values(&world, "Musing").into_iter();
        all.filter(|(_, musing)| musing[0] == first)
            .map(|(_, musing)| (musing[2] / 3, musing[3]))
            .collect()
    };
    let of = |thoughts: &[(u32, u32)], number: u32| thoughts.iter().any(|&(it, _)| it == number);
    // Within a turn it has one thought.
    assert_eq!(thinks(&calm, 450).len(), 1);
    // Dry, it thinks of water before long, and else it does not; and of
    // its friend beside it, whom the thought is about.
    let (quiet, thirsty) = (thinks(&calm, 4500), thinks(&dry, 4500));
    assert_eq!(quiet.len(), 10);
    assert!(!of(&quiet, thought("thirsty")) && of(&thirsty, thought("thirsty")));
    assert!(quiet.contains(&(thought("friend"), second)), "{quiet:?}");
    // The oldest goes once it has had as many as are kept.
    assert_eq!(thinks(&calm, 450 * 45).len(), 40);
    // Asleep, it has none.
    let line = calm.line("dwarf-0").to_string();
    let lying = line.replacen(r#""Rest": {"#, r#""Rest": {"asleep": Bool(true), "#, 1);
    let asleep = Scene(calm.0.replacen(&line, &lying, 1));
    assert!(thinks(&asleep, 450).is_empty());
}

#[test]
fn a_dwarf_seeks_the_company_of_one_it_might_have_a_child_with() {
    // D-528: the first of three likes the second a little; the third,
    // farther off, of the other sex, it does not know. Of one sex with the
    // second, it seeks the third; all of one sex, its friend.
    let base = Scene::new("carry-three").minds_regard("dwarf-0", "dwarf-1", 60);
    let sexes = |third: u32| {
        [("dwarf-0", 0), ("dwarf-1", 0), ("dwarf-2", third)]
            .into_iter()
            .fold(base.clone(), |scene, (id, sex)| {
                scene
                    .with(id, "Sex", "number", &format!("Int({sex})"))
                    .with(id, "Chatter", "company", "Int(100)")
            })
    };
    let sought = |scene: &Scene| {
        let first = scene.slot("dwarf-0");
        let mind = |world: &World| value(world, "Mind", first).unwrap();
        let (world, _) = scene.play_until(200, |world| mind(world)[0] == word("tasks", "chat"));
        mind(&world)[4]
    };
    let (apart, alike) = (sexes(1), sexes(0));
    assert_eq!(sought(&apart), apart.slot("dwarf-2"));
    assert_eq!(sought(&alike), alike.slot("dwarf-1"));
}

#[test]
fn what_lies_over_a_hole_falls_to_the_floor_below() {
    // D-519: a slate where the floor is gone, two levels of it; it lies on
    // the third. One beside the hole lies where it was.
    let air = |z: u32| {
        format!(
            r#"(id: "air-{z}", components: {{"Air": {{"cx": Int(1), "cy": Int(0), "z": Int({z}), "row12": Int(8)}}}}),"#
        )
    };
    let slate = |id: &str, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("slate")
        )
    };
    let scene = Scene::new("minds-pair")
        .work_add(&air(0))
        .work_add(&air(1))
        .work_add(&slate("over", 19))
        .work_add(&slate("beside", 20));
    let world = scene.play_with(1, &["grasp"]);
    let level = |id: &str| value(&world, "Tile", scene.slot(id)).unwrap()[2];
    assert_eq!((level("over"), level("beside")), (2, 0));
}

#[test]
fn a_buyer_calls_its_seller_and_deals_once_it_is_heeded() {
    // D-519: before, it dealt with one that went on with its work.
    // The miner with a hammer it has no use for, and a smith who wants it.
    let scene = Scene::new("barter").work_stack("hammer", "bronze-hammer", 1, "backpack-0");
    let (hammer, buyer) = (scene.slot("hammer"), scene.slot("dwarf-1"));
    let (seller, had) = (scene.slot("dwarf-0"), scene.slot("backpack-0"));
    let called = |world: &World| {
        let said = values(world, "Utterance").into_iter();
        let mut calls = said.filter(|(_, it)| it[0] == buyer && it[2] == 7);
        calls.any(|(_, it)| it[3] == seller)
    };
    let (world, calls) = scene.play_until(400, called);
    assert!(calls, "it calls the miner");
    assert_eq!(value(&world, "Attached", hammer).unwrap()[0], had, "before");
    let (_, dealt) = scene.play_until(400, |world| {
        value(world, "Attached", hammer).unwrap()[0] != had
    });
    assert!(dealt, "and has it after");
}

#[test]
fn a_dwarf_thinks_of_what_befell_it_lately() {
    // Each of these a moment ago: what it thinks of, with nothing else
    // much on its mind.
    let thinks = |what: u32, of: &str| {
        let note = format!(
            r#"(id: "note", components: {{"Note": {{"who": Signal(Entity("dwarf-0")), "what": Int({what}), "other": Signal(Entity("dwarf-1")), "when": Int(1)}}}}),"#
        );
        let scene = Scene::new("minds-pair").work_add(&note);
        let first = scene.slot("dwarf-0");
        let world = scene.play_with(2600, &["muse"]);
        let all = values(&world, "Musing").into_iter();
        let mut its = all.filter(|(_, musing)| musing[0] == first);
        assert!(
            its.any(|(_, musing)| musing[2] / 3 == thought(of)),
            "{what} {of}"
        );
    };
    for (what, of) in [
        (8, "grief"),
        (11, "wore_out"),
        (14, "built"),
        (15, "slipped"),
        (17, "quarrel"),
        (18, "new_friend"),
        (20, "robbed"),
        (22, "cave_in"),
    ] {
        thinks(what, of);
    }
}

#[test]
fn a_buyer_whose_seller_does_not_heed_it_gives_up() {
    // D-519: the miner that offers the hammer is tired, and lies down as
    // the smith sets out for it: the smith calls it a while, pays nothing,
    // and goes back to its day. Before, it stood there till the miner woke.
    let scene = Scene::new("barter")
        .work_stack("hammer", "bronze-hammer", 1, "backpack-0")
        .with("dwarf-0", "Rest", "amount", "Int(600)");
    let (hammer, buyer) = (scene.slot("hammer"), scene.slot("dwarf-1"));
    let deals = |ticks: u64| {
        let world = scene.play(ticks);
        assert_eq!(
            value(&world, "Attached", hammer).unwrap()[0],
            scene.slot("backpack-0")
        );
        value(&world, "Mind", buyer).unwrap()[0] == word("tasks", "deal")
    };
    assert!(deals(100), "it calls it");
    assert!(!deals(180) && !deals(400), "given up");
}

#[test]
fn a_mother_bears_no_other_child_while_her_last_is_at_the_breast() {
    // D-523: two fond of each other, with beds to spare, the colony looked
    // at once a second. While the first is nursed there is no second.
    let scene = Scene::new("plan-pair")
        .housed(5)
        .with("dwarf-1", "Sex", "number", "Int(1)")
        .minds_regard("dwarf-0", "dwarf-1", 500)
        .minds_regard("dwarf-1", "dwarf-0", 500);
    let born = |nursing: u32| {
        let world = scene.play_composed(400, |text| {
            text.replace(
                r#""look_every": 4500, "odds": 1, "food": 1500, "mood": 100,"#,
                r#""look_every": 60, "odds": 1, "food": 0, "mood": -1000,"#,
            )
            .replace(r#""nursing": 13500"#, &format!(r#""nursing": {nursing}"#))
        });
        values(&world, "Youth").len()
    };
    assert_eq!(born(13500), 1);
    assert!(born(0) > 1);
}
