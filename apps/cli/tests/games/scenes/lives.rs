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
        20,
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
    let (world, buried) = scene.play_until(7000, |world| value(world, "Buried", old).is_some());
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
    // D-575: it is told of, with what was bought and what for.
    let noted = |world: &World| {
        let mut notes = values(world, "Note").into_iter();
        let trade = notes.find(|(_, note)| note[2] == 37)?.1;
        Some((trade[0], trade[3], trade[6] / 1000))
    };
    let (world, told) = scene.play_until(400, |world| noted(world).is_some());
    assert!(told);
    assert_eq!(
        noted(&world),
        Some((buyer, seller, kind_number("bronze-hammer")))
    );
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
        (38, "envious"),
    ] {
        thinks(what, of);
    }
}

#[test]
fn a_thought_has_what_lies_behind_it_and_what_is_to_come() {
    // D-553: of one it cannot stand, that they were friends once, or whose side
    // it took; of a wound, the beast; of all, what it means to do about it.
    let number = |file: &str, name: &str| -> u32 {
        let path = format!("../../packages/games/colony/data/content/{file}.ron");
        let text = std::fs::read_to_string(path).unwrap();
        let names = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("(name: \""));
        let at = names
            .map(|line| line.split('"').next().unwrap())
            .position(|it| it == name);
        u32::try_from(at.unwrap()).unwrap()
    };
    let musings = |scene: &Scene| {
        let first = scene.slot("dwarf-0");
        let world = scene.play_with(6000, &["muse"]);
        let all = values(&world, "Musing").into_iter();
        let its = all.filter(|(_, musing)| musing[0] == first);
        its.map(|(_, musing)| musing).collect::<Vec<_>>()
    };
    let behind = |musings: &[Vec<u32>], past: &str| {
        let past = number("pasts", past);
        musings
            .iter()
            .any(|it| it[6] > 0 && (it[6] - 1) / 3 == past)
    };
    let tie = |more: &str| {
        let line = format!(
            r#"(id: "tie", components: {{"Regard": {{"who": Signal(Entity("dwarf-0")), "whom": Signal(Entity("dwarf-1")), {more}, "through": Signal(None)}}}}),"#
        );
        Scene::new("minds-pair").work_add(&line)
    };
    let foe = musings(&tie(
        r#""warmth": Int(-900), "best": Int(300), "last": Int(17)"#,
    ));
    assert!(behind(&foe, "turned") && behind(&foe, "row"), "{foe:?}");
    let hopes = number("hopes", "foe");
    let hoped = foe
        .iter()
        .filter(|it| it[9] > 0 && (it[9] - 1) / 3 == hopes);
    assert!(hoped.count() > 0, "{foe:?}");
    let friend = musings(&tie(
        r#""warmth": Int(900), "worst": Int(-500), "last": Int(10)"#,
    ));
    assert!(
        behind(&friend, "made_up") && behind(&friend, "fed"),
        "{friend:?}"
    );
    // What befell it: a fall, long ago, though it is of no thought any more.
    let wounded = |what: u32| {
        let note = format!(
            r#"(id: "note", components: {{"Note": {{"who": Signal(Entity("dwarf-0")), "what": Int({what}), "other": Signal(None), "when": Int(1)}}}}),"#
        );
        let scene = Scene::new("minds-pair").work_add(&note);
        musings(&scene.also(
            "dwarf-0-chest",
            r#""Wound": {"kind": Int(3), "left": Int(900000)}"#,
        ))
    };
    assert!(behind(&wounded(2), "fall"));
    assert!(behind(&wounded(22), "roof"));
    // It came here with nothing, and thinks of it when it is content.
    let glad = Scene::new("minds-pair").minds_mood("dwarf-0", 900);
    assert!(behind(&musings(&glad), "first_day"));
}

#[test]
fn a_turn_done_one_is_remembered_and_a_friend_who_stands_by_takes_sides() {
    // D-552: the second is shoved by the third, and the first, its friend, is
    // there: it thinks the worse of the third, for the second's sake.
    let note = |what: u32| {
        format!(
            r#"(id: "note", components: {{"Note": {{"who": Signal(Entity("dwarf-1")), "what": Int({what}), "other": Signal(Entity("dwarf-2")), "when": Int(0)}}}}),"#
        )
    };
    let regard = |scene: &Scene, world: &World, who: &str, whom: &str| {
        let (who, whom) = (scene.slot(who), scene.slot(whom));
        let mut all = values(world, "Regard").into_iter();
        let its = all.find(|(_, regard)| regard[0] == who && regard[2] == whom);
        its.map(|(_, regard)| regard)
    };
    let after = |what: u32| {
        let scene = Scene::new("carry-three")
            .minds_regard("dwarf-0", "dwarf-1", 600)
            .minds_regard("dwarf-1", "dwarf-2", -50)
            .work_add(&note(what));
        let world = scene.play_with(3, &["feel"]);
        let friend = regard(&scene, &world, "dwarf-0", "dwarf-2");
        let own = regard(&scene, &world, "dwarf-1", "dwarf-2").unwrap();
        (scene.slot("dwarf-1"), friend, own)
    };
    let (second, friend, own) = after(7);
    let friend = friend.unwrap();
    assert_eq!((friend[4].cast_signed(), friend[12]), (-20, second));
    // Its bad turns, the last of them, and when.
    assert_eq!((own[9], own[10]), (1, 7), "{own:?}");
    // Fed by it, the friend warms to it instead.
    let (_, friend, own) = after(10);
    assert_eq!(friend.unwrap()[4].cast_signed(), 20);
    assert_eq!((own[8], own[10]), (1, 10), "{own:?}");
    // Till then it rather liked that one: it knows for whose sake it no longer
    // does.
    let scene = Scene::new("carry-three")
        .minds_regard("dwarf-0", "dwarf-1", 600)
        .minds_regard("dwarf-0", "dwarf-2", 5)
        .work_add(&note(7));
    let world = scene.play_with(3, &["feel"]);
    let turned = regard(&scene, &world, "dwarf-0", "dwarf-2").unwrap();
    assert!(turned[4].cast_signed() <= -15 && turned[12] == second);
    // What nobody did to anybody, no friend minds.
    assert!(after(15).1.is_none());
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

impl Scene {
    /// The scene with `dwarf` dead: its heart stopped.
    fn dead(self, dwarf: &str) -> Self {
        self.with(&format!("{dwarf}-heart"), "Health", "amount", "Int(0)")
    }

    /// The scene with `component` of `value` on the entity `id` besides.
    fn also(self, id: &str, component: &str) -> Self {
        let line = self.line(id).to_string();
        let more = line.replacen("components: {", &format!("components: {{{component}, "), 1);
        assert_ne!(line, more);
        Self(self.0.replacen(&line, &more, 1))
    }

    /// The scene with a grave marked at `at`.
    fn grave(self, at: (i32, i32)) -> Self {
        self.work_add(&super::room::marked("grave", 23, at))
    }
}

/// What `who` has lost by the death of `of`, if it knows of it or misses it.
fn loss(world: &World, who: u32, of: u32) -> Option<Vec<u32>> {
    let all = values(world, "Loss").into_iter();
    let mut its = all.filter(|(_, loss)| loss[0] == who && loss[2] == of);
    its.next().map(|(_, loss)| loss)
}

#[test]
fn one_dead_is_at_nothing_shows_no_heart_and_changes_no_more() {
    // D-531: it was talking, half asleep and fond of the one beside it.
    // Before, it stood there talking on, dozing and waking, a heart over it.
    let scene = Scene::new("minds-pair")
        .minds_regard("dwarf-0", "dwarf-1", 900)
        .minds_mood("dwarf-0", 300);
    let task = format!("Int({})", word("tasks", "chat"));
    let line = scene.line("dwarf-0").to_string();
    let doing = line
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": {task}, "working": Bool(true), "#),
            1,
        )
        .replacen(r#""Rest": {"#, r#""Rest": {"asleep": Bool(true), "#, 1);
    let scene = Scene(scene.0.replacen(&line, &doing, 1));
    let gone = scene.clone().dead("dwarf-0");
    let (body, heart) = (gone.slot("dwarf-0"), gone.slot("dwarf-0-fond"));
    let hidden = |scene: &Scene| value(&scene.play(20), "Hide", heart).unwrap()[0] == 1;
    assert!(hidden(&gone) && !hidden(&scene));
    let (soon, later) = (gone.play(20), gone.play(400));
    for world in [&soon, &later] {
        let mind = value(world, "Mind", body).unwrap();
        assert_eq!((mind[0], mind[1]), (word("tasks", "dead"), 0));
        assert_eq!(value(world, "Rest", body).unwrap()[2], 0, "not asleep");
        assert!(value(world, "Dead", body).is_some());
    }
    for still in ["Rest", "Mood", "Walker"] {
        assert_eq!(
            value(&soon, still, body),
            value(&later, still, body),
            "{still}"
        );
    }
}

#[test]
fn a_death_is_found_by_who_sees_it_and_told_to_those_who_do_not() {
    // D-532: one lies dead by the second; the third is out of sight, far
    // off on the surface. The second learns of it at once and goes to tell.
    let base = Scene::new("camp")
        .with("dwarf-2", "Walker", "x", "Int(3)")
        .dead("dwarf-0");
    let [body, near, far] = ["dwarf-0", "dwarf-1", "dwarf-2"].map(|id| base.slot(id));
    let world = base.play(5);
    let found = loss(&world, near, body).expect("it sees it");
    assert_eq!(found[8], u32::MAX, "told by nobody");
    assert!(noted(&world, near, 8, body));
    assert!(loss(&world, far, body).is_none());
    let (_, sets_out) = base.play_until(200, |world| {
        value(world, "Mind", near).unwrap()[0] == word("tasks", "news")
    });
    assert!(sets_out, "to tell it");
    let (world, told) = base.play_until(900, |world| loss(world, far, body).is_some());
    assert!(told);
    // By the second, or by another that had learned of it.
    let by = loss(&world, far, body).unwrap()[8];
    assert!(by == near || loss(&world, by, body).is_some(), "{by}");
}

#[test]
fn what_the_dead_had_is_taken_off_it_for_its_heir_before_it_is_buried() {
    // D-534: the mason dead, the architect its child: its pack and pick are
    // off it before it lies in its grave, and the architect's.
    let kin = r#"(id: "kin", components: {"Kin": {"parent": Signal(Entity("dwarf-1")), "child": Signal(Entity("dwarf-0"))}}),"#;
    let scene = Scene::new("plan-pair")
        .housed(2)
        .work_add(kin)
        .grave((24, 12))
        .dead("dwarf-1");
    let [body, heir, pack, pick] =
        ["dwarf-1", "dwarf-0", "backpack-1", "pick-1"].map(|id| scene.slot(id));
    let root = |world: &World, mut at: u32| {
        while let Some(link) = value(world, "Attached", at).filter(|link| link[2] != 0) {
            at = link[0];
        }
        at
    };
    assert_eq!(root(&scene.play(0), pack), body);
    let laid = |world: &World| value(world, "Dead", body).is_some_and(|dead| dead[1] > 0);
    let (world, in_grave) = scene.play_until(1500, laid);
    assert!(in_grave, "in its grave");
    for thing in [pack, pick] {
        assert_ne!(root(&world, thing), body, "off it");
        assert_eq!(value(&world, "Owner", thing).unwrap()[0], heir);
    }
    // And come for: laid down by the grave, it is taken up by its heir.
    let bare = scene.clone().without("coin-1").without("waterskin-1");
    let [body, heir, pick] = ["dwarf-1", "dwarf-0", "pick-1"].map(|id| bare.slot(id));
    let _ = body;
    let comes = |world: &World| {
        let mind = value(world, "Mind", heir).unwrap();
        mind[0] == word("tasks", "outfit") && root(world, pick) == heir
    };
    assert!(bare.play_until(4000, comes).1, "the pick, by its heir");
}

#[test]
fn a_pack_too_heavy_to_lift_is_emptied_before_its_dead_is_buried() {
    // D-574: five stones in the dead one's pack, two kilograms each: over the
    // eight that two hands lift.
    let scene = Scene::new("plan-pair")
        .housed(2)
        .grave((24, 12))
        .work_stack("stones", "stone", 5, "backpack-1")
        .dead("dwarf-1");
    let body = scene.slot("dwarf-1");
    let laid = |world: &World| value(world, "Dead", body).is_some_and(|dead| dead[1] > 0);
    let (world, in_grave) = scene.play_until(3000, laid);
    assert!(in_grave, "in its grave");
    let pack = scene.slot("backpack-1");
    assert_ne!(value(&world, "Attached", pack).unwrap()[0], body);
}

#[test]
fn what_no_heir_came_for_is_the_colonys_once_the_cairn_stands() {
    // D-534: a goblet of the second's, taken off the first, lies by its
    // cairn; another, five tiles off, is the second's still.
    let goblet = |id: &str, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("gold-goblet")
        )
    };
    let scene = Scene::new("treasury").dead("dwarf-0");
    let at = value(&scene.play(0), "Walker", scene.slot("dwarf-0")).unwrap()[0].cast_signed();
    let scene = scene
        .also("dwarf-0", r#""Buried": {}"#)
        .work_add(&goblet("by", at + 1))
        .work_add(&goblet("off", at + 5));
    let y = value(&scene.play(0), "Walker", scene.slot("dwarf-0")).unwrap()[1];
    assert_eq!(y, 12);
    let world = scene.play_with(1, &["society"]);
    let owned = |id: &str| value(&world, "Owner", scene.slot(id)).is_some();
    assert_eq!((owned("by"), owned("off")), (false, true));
}

#[test]
fn those_who_cared_come_to_the_funeral_and_say_farewell_and_others_stay_away() {
    // D-533: one lies in its grave; the second was fond of it, and the third
    // could not stand it. The cairn is raised only once the funeral is over.
    let scene = Scene::new("carry-three")
        .minds_regard("dwarf-1", "dwarf-0", 600)
        .minds_regard("dwarf-2", "dwarf-0", -600)
        .dead("dwarf-0");
    let at = value(&scene.play(0), "Walker", scene.slot("dwarf-0")).unwrap();
    // Both know of it already: the plan keeps a grave for a death known of.
    let knows = |who: &str, weight: u32| {
        format!(
            r#"(id: "{who}-lost", components: {{"Loss": {{"who": Signal(Entity("{who}")), "of": Signal(Entity("dwarf-0")), "told": Signal(None), "weight": Int({weight})}}}}),"#
        )
    };
    let scene = scene
        .grave((at[0].cast_signed(), at[1].cast_signed()))
        .work_add(&knows("dwarf-1", 600))
        .work_add(&knows("dwarf-2", 0));
    let [body, friend, foe] = ["dwarf-0", "dwarf-1", "dwarf-2"].map(|id| scene.slot(id));
    let mourns = |world: &World, who: u32| {
        value(world, "Mind", who).unwrap()[..2] == [word("tasks", "mourn"), 1]
    };
    let (world, there) = scene.play_until(600, |world| mourns(world, friend));
    assert!(there, "by the grave");
    assert!(value(&world, "Buried", body).is_none(), "not yet");
    let foes = std::cell::Cell::new(false);
    let (world, _) = scene.play_until(1500, |world| {
        foes.set(foes.get() || value(world, "Mind", foe).unwrap()[0] == word("tasks", "mourn"));
        false
    });
    assert!(!foes.get(), "the third never comes");
    let (kind, hard) = (loss(&world, friend, body), loss(&world, foe, body));
    assert_eq!(kind.unwrap()[12], 1, "farewell");
    assert_eq!((hard.as_ref().unwrap()[10], hard.unwrap()[12]), (0, 0));
}

#[test]
fn one_that_never_came_back_is_missed_and_looked_for_and_its_friends_grow_dark() {
    // D-532: the second's friend dies out of its sight, a level down. Three
    // minutes on it is missed, a weight on the second that does not wear
    // off, and looked for, and found.
    let scene = Scene::new("deal-apart").minds_regard("dwarf-0", "dwarf-1", 800);
    let scene = scene.work_on_level("dwarf-1", 1).dead("dwarf-1");
    let (friend, body) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let missed = |world: &World| loss(world, friend, body).is_some_and(|loss| loss[11] == 1);
    assert!(loss(&scene.play_with(2600, &["mourn"]), friend, body).is_none());
    let world = scene.play_with(2800, &["mourn"]);
    assert!(missed(&world));
    let weight = |world: &World| loss(world, friend, body).unwrap()[10];
    assert_eq!(weight(&world), weight(&scene.play_with(9000, &["mourn"])));
    let mood = |scene: &Scene| {
        let world = scene.play_with(3600, &["mourn", "feel"]);
        value(&world, "Mood", friend).unwrap()[0].cast_signed()
    };
    let alive = Scene::new("deal-apart").work_on_level("dwarf-1", 1);
    assert!(
        mood(&scene) < mood(&alive) - 300,
        "{} {}",
        mood(&scene),
        mood(&alive)
    );
}

#[test]
fn a_friend_goes_to_look_for_one_it_misses_and_finds_it() {
    // D-532: missed, it lies far off across the surface, where it was last
    // seen: the friend sets out for there, and finds it.
    let lost = r#"(id: "lost", components: {"Loss": {"who": Signal(Entity("dwarf-1")), "of": Signal(Entity("dwarf-2")), "x": Int(3), "y": Int(15), "told": Signal(None), "weight": Int(900), "missing": Bool(true)}}),"#;
    let scene = Scene::new("camp")
        .with("dwarf-2", "Walker", "x", "Int(3)")
        .dead("dwarf-2")
        .work_add(lost);
    let (friend, body) = (scene.slot("dwarf-1"), scene.slot("dwarf-2"));
    let looks = |world: &World| value(world, "Mind", friend).unwrap()[0] == word("tasks", "search");
    assert!(scene.play_until(300, looks).1, "it goes to look");
    let found = |world: &World| loss(world, friend, body).is_some_and(|loss| loss[11] == 0);
    let (world, found) = scene.play_until(1500, found);
    assert!(found && !looks(&scene.play(world.tick() + 5)));
}

#[test]
fn one_that_grieves_thinks_of_whom_it_lost() {
    // D-532: of one it misses, of one not buried, and of one that is.
    let thinks = |missing: bool, buried: bool, of: &str| {
        let lost = format!(
            r#"(id: "lost", components: {{"Loss": {{"who": Signal(Entity("dwarf-0")), "of": Signal(Entity("dwarf-1")), "told": Signal(None), "weight": Int(900), "missing": Bool({missing})}}}}),"#
        );
        let scene = Scene::new("minds-pair").dead("dwarf-1").work_add(&lost);
        let scene = if buried {
            scene.also("dwarf-1", r#""Buried": {}"#)
        } else {
            scene
        };
        let who = scene.slot("dwarf-0");
        let world = scene.play_with(2600, &["muse"]);
        let mut all = values(&world, "Musing").into_iter();
        assert!(
            all.any(|(_, musing)| musing[0] == who && musing[2] / 3 == thought(of)),
            "{of}"
        );
    };
    thinks(true, false, "missing");
    thinks(false, false, "unburied");
    thinks(false, true, "mourns");
}

#[test]
fn grief_wears_off_once_the_dead_is_buried_and_sooner_after_a_farewell() {
    // D-532, D-533: a point of it each 36 ticks, or each 9 for one that said
    // farewell; and none while the dead lies unburied.
    let left = |buried: bool, farewell: bool| {
        let lost = format!(
            r#"(id: "lost", components: {{"Loss": {{"who": Signal(Entity("dwarf-0")), "of": Signal(Entity("dwarf-1")), "told": Signal(None), "weight": Int(900), "farewell": Bool({farewell})}}}}),"#
        );
        let scene = Scene::new("minds-pair").dead("dwarf-1").work_add(&lost);
        let scene = if buried {
            scene.also("dwarf-1", r#""Buried": {}"#)
        } else {
            scene
        };
        let world = scene.play_with(360, &["mourn"]);
        loss(&world, scene.slot("dwarf-0"), scene.slot("dwarf-1")).unwrap()[10]
    };
    assert_eq!(left(false, false), 900, "unburied");
    assert_eq!(left(true, false), 890);
    assert_eq!(left(true, true), 860);
}

#[test]
fn past_its_prime_a_dwarf_stiffens_and_weakens_and_an_organ_fails_till_it_is_eased() {
    // D-536: seventy, a birthday a tick away.
    let scene = aged(Scene::new("carry-pair"), "dwarf-0", 900_000)
        .with("dwarf-0", "Age", "born", "Int(-209999)")
        .with("dwarf-0", "Age", "years", "Int(69)");
    let (old, heart) = (scene.slot("dwarf-0"), scene.slot("dwarf-0-heart"));
    let world = scene.play_with(3, &["aging"]);
    assert_eq!(value(&world, "Age", old).unwrap()[1], 70);
    assert_eq!(value(&world, "Stiff", old).unwrap()[0], 40);
    // A birthday that hits hard: its temper is much changed, and it is told.
    let hit = scene.play_composed(3, |text| {
        text.replace(r#""shift_odds": 20"#, r#""shift_odds": 1"#)
    });
    assert!(noted(&hit, old, 25, u32::MAX));
    let temper = |world: &World| value(world, "Temper", old).unwrap();
    assert_ne!(temper(&hit), temper(&scene.play(0)));
    let brawn = |world: &World| -> u32 {
        let parts = values(world, "Brawn").into_iter();
        parts
            .filter(|(part, _)| value(world, "Attached", *part).is_some_and(|link| link[0] == old))
            .map(|(_, brawn)| brawn[0])
            .sum()
    };
    assert!(brawn(&world) < brawn(&scene.play_with(0, &["aging"])));
    // It takes longer over the same way than one in its prime.
    let came = |stiff: u32| {
        let line = scene.line("dwarf-0").to_string();
        let going = line.replacen(
            r#""Destination": {}"#,
            r#""Destination": {"set": Bool(true), "x": Int(21), "y": Int(12)}"#,
            1,
        );
        assert_ne!(line, going);
        let going = Scene(scene.0.replacen(&line, &going, 1));
        let going = going.also("dwarf-0", &format!(r#""Stiff": {{"more": Int({stiff})}}"#));
        let there = |world: &World| value(world, "Walker", old).unwrap()[0] >= 18;
        (1..60).find(|&ticks| there(&going.play_with(ticks, &["walk"])))
    };
    assert!(came(50) > came(0), "{:?} {:?}", came(50), came(0));
    // Its odds sure, it comes down with one ailment or another within a year.
    let ill = scene.play_composed(3100, |text| {
        text.replace(r#""ail_odds": 12"#, r#""ail_odds": 1000"#)
    });
    let parts = values(&ill, "Wound").into_iter();
    assert!(parts.filter(|(_, wound)| wound[0] >= 5).count() >= 1);
    assert!(noted(&ill, old, 26, u32::MAX));
    // A heart failing wastes away; eased by a healer, it does not, till the
    // remedy wears off, and it wants easing again.
    let failing = |left: u32, tended: bool| {
        scene.clone().also(
            "dwarf-0-heart",
            &format!(
                r#""Wound": {{"kind": Int(6), "left": Int({left}), "tended": Bool({tended}), "known": Bool(true)}}"#
            ),
        )
    };
    let health = |scene: &Scene| {
        let world = scene.play_with(3000, &["injury", "health"]);
        value(&world, "Health", heart).unwrap()[0]
    };
    assert!(health(&failing(9000, false)) < health(&failing(9000, true)));
    let wound = value(&failing(2, true).play_with(5, &["injury"]), "Wound", heart).unwrap();
    assert_eq!((wound[0], wound[2], wound[3]), (6, 0, 1), "back, and known");
}
