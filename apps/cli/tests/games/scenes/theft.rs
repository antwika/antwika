//! Theft and justice (D-170): a dwarf takes another's thing when what it
//! would gain outweighs the fine as likely as it is to be caught, and
//! its conscience; a theft seen is a crime, and the judge tries the
//! thief: it pays the victim the thing's worth, and the colony the fine.

use super::*;

impl Scene {
    /// The scene with the second dwarf's gold goblet lying at `at`.
    pub(super) fn theft_goblet(self, (x, y): (i32, i32)) -> Self {
        self.work_add(&format!(
            r#"(id: "goblet", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("gold-goblet")
        ))
    }

    /// The scene with the goblet just taken by the first dwarf's hand out
    /// of `from`.
    fn theft_taken(self, from: &str) -> Self {
        let line = self.line("dwarf-0-hand-1").to_string();
        let start = line.find(r#""Deed": {"#).unwrap();
        let end = start + line[start..].find('}').unwrap() + 1;
        let deed = format!(
            r#""Deed": {{"act": Int(1), "item": Signal(Entity("goblet")), "into": Signal({from}), "done": Bool(true), "count": Int(1), "kind": Int(0)}}"#
        );
        let taken = format!("{}{deed}{}", &line[..start], &line[end..]);
        Self(self.0.replacen(&line, &taken, 1))
    }

    /// The scene with the colony's thieves seldom convicted: one of ten,
    /// so that a theft none sees seldom costs the thief.
    fn theft_seldom_convicted(self) -> Self {
        let line = self.line("colony").to_string();
        let seldom = line.replacen(
            r#""Polity": {"#,
            r#""Polity": {"thefts": Int(10), "convictions": Int(1), "#,
            1,
        );
        Self(self.0.replacen(&line, &seldom, 1))
    }

    /// The scene with the first dwarf caring `care` for others.
    fn theft_care(self, care: u32) -> Self {
        self.with("dwarf-0", "Temper", "care", &format!("Int({care})"))
    }
}

/// The colony's thefts and convictions in `world`.
fn justice(world: &World) -> (u32, u32) {
    let polity = &values(world, "Polity")[0].1;
    (polity[8], polity[9])
}

#[test]
fn a_dwarf_with_no_conscience_takes_anothers_thing_where_none_sees_it() {
    // The second's gold goblet lies by the first, out of the second's
    // sight, and thieves are seldom convicted.
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .theft_seldom_convicted();
    let taken = |scene: &Scene| {
        let world = scene.play(300);
        let link = value(&world, "Attached", scene.slot("goblet")).unwrap();
        (link[0] == scene.slot("backpack-0"), justice(&world).0)
    };
    assert_eq!(
        taken(&scene.clone().theft_care(0)),
        (true, 11),
        "taken, unseen"
    );
    // Caring for others as most do, it leaves it.
    assert_eq!(taken(&scene.theft_care(700)), (false, 10));
}

#[test]
fn a_dwarf_with_a_full_pack_steals_nothing() {
    // Its coins and waterskin fill its pack, and the goblet could go only
    // into its hand and down again, a theft each time (D-253).
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .theft_seldom_convicted()
        .theft_care(0);
    let thefts = |places: u32| {
        let full = scene.clone().with(
            "backpack-0",
            "Container",
            "capacity",
            &format!("Int({places})"),
        );
        justice(&full.play(300)).0
    };
    assert_eq!((thefts(2), thefts(3)), (10, 11));
}

#[test]
fn a_theft_seen_is_a_crime() {
    // The first's hand took the second's goblet, the second beside it.
    let scene = Scene::new("theft").theft_goblet((16, 12));
    let near = scene.line("dwarf-1").to_string();
    let moved = near.replacen("at: (28, 12)", "at: (17, 12)", 1);
    let scene = Scene(scene.0.replacen(&near, &moved, 1));
    let scene = scene.theft_taken("None");
    let world = scene.play_with(1, &["society"]);
    assert_eq!(justice(&world).0, 1);
    let crimes = values(&world, "Crime");
    assert_eq!(crimes.len(), 1);
    let crime = &crimes[0].1;
    // Its thief, victim, thing, worth, and who saw it.
    assert_eq!(
        (crime[0], crime[2], crime[4], crime[6], crime[7]),
        (
            scene.slot("dwarf-0"),
            scene.slot("dwarf-1"),
            scene.slot("goblet"),
            30,
            1
        )
    );
    // And noted, in the colony's story (D-424).
    let thief = scene.slot("dwarf-0");
    assert!(
        values(&world, "Note")
            .iter()
            .any(|(_, note)| note[0] == thief && note[2] == 20)
    );
}

#[test]
fn a_thing_it_carries_already_or_is_yet_to_be_tried_for_is_not_stolen_again() {
    // The first's hand took the second's goblet up off the floor, a
    // theft; or out of its own pack, where it had it already; or with a
    // crime for it yet to be tried: neither is another (D-258).
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-0")), "victim": Signal(Entity("dwarf-1")), "thing": Signal(Entity("goblet")), "worth": Int(30), "seen": Int(1)}}),"#;
    let thefts = |from: &str, crime: &str| {
        let scene = Scene::new("theft")
            .theft_goblet((16, 12))
            .work_add(crime)
            .theft_taken(from);
        justice(&scene.play_with(1, &["society"])).0
    };
    assert_eq!(thefts("None", ""), 1);
    assert_eq!(thefts(r#"Entity("backpack-0")"#, ""), 0);
    assert_eq!(thefts("None", crime), 0);
}

#[test]
fn the_judge_tries_a_thief_seen_who_gives_the_thing_back_and_pays_the_fine() {
    // The first stole the second's goblet, seen, and carries it in its
    // pack; the second is judge. Tried, the thief pays the colony the fine
    // and sets the goblet down, the second's still; the crime is done with
    // once it has (D-394). Before, the thief paid the victim its worth and
    // kept it: a theft caught was a sale at a coin's worth.
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-0")), "victim": Signal(Entity("dwarf-1")), "thing": Signal(Entity("goblet")), "worth": Int(30), "seen": Int(1)}}),"#;
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .with(
            "goblet",
            "Attached",
            "to",
            r#"Signal(Entity("backpack-0"))"#,
        )
        .with("goblet", "Attached", "how", &format!("Int({INSIDE})"))
        .work_add(crime)
        .with("colony", "Polity", "judge", r#"Signal(Entity("dwarf-1"))"#);
    let (world, tried) = scene.play_until(900, |world| values(world, "Crime").is_empty());
    assert!(tried, "tried and given back");
    let balance = |id| value(&world, "Account", scene.slot(id)).unwrap()[0] as i32;
    // The fine near two fifths of its worth, as the colony voted: they care that
    // far of the way from the least to the most a dwarf may.
    assert_eq!((balance("dwarf-0"), balance("dwarf-1")), (-11, 0));
    let goblet = scene.slot("goblet");
    assert_eq!(
        value(&world, "Owner", goblet).unwrap()[0],
        scene.slot("dwarf-1")
    );
    assert_eq!(
        value(&world, "Attached", goblet).unwrap()[1],
        LOOSE,
        "set down"
    );
    assert_eq!(justice(&world).1, 1);
    // The fine noted, in the colony's story (D-424).
    let thief = scene.slot("dwarf-0");
    assert!(
        values(&world, "Note")
            .iter()
            .any(|(_, note)| note[0] == thief && note[2] == 21)
    );
}

#[test]
fn a_judge_seen_stealing_is_voted_out_and_tried_by_the_next() {
    // The third dwarf, judge, was seen taking the second's goblet; the
    // first is treasurer. The two others care for others more than they
    // are fond of the judge: they vote it out, choose the second judge,
    // and it tries the old one (D-264). Fond of the judge, they keep it,
    // and it is never tried.
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-2")), "victim": Signal(Entity("dwarf-1")), "thing": Signal(Entity("goblet")), "worth": Int(30), "seen": Int(1)}}),"#;
    let scene = Scene::new("impeach")
        .theft_goblet((15, 11))
        .work_add(crime)
        .with(
            "colony",
            "Polity",
            "treasurer",
            r#"Signal(Entity("dwarf-0"))"#,
        )
        .with("colony", "Polity", "judge", r#"Signal(Entity("dwarf-2"))"#);
    let tried = |scene: &Scene| {
        let (world, tried) = scene.play_until(900, |world| values(world, "Crime").is_empty());
        let judge = values(&world, "Polity")[0].1[6];
        // Its fall, and who came after it, are in the colony's story (D-556).
        let old = scene.slot("dwarf-2");
        let notes = values(&world, "Note");
        let told = |what: u32, who: u32| {
            let mut its = notes.iter().map(|(_, note)| (note[2], note[0]));
            its.any(|it| it == (what, who))
        };
        assert_eq!(told(34, old), judge != old);
        assert_eq!(told(33, judge), judge != old);
        (tried, judge == old)
    };
    assert_eq!(tried(&scene), (true, false));
    // Fond of the judge, and fonder of the treasurer, who keeps its
    // office at the vote at the start.
    let fond = |who: &str, whom: &str, warmth: u32| {
        format!(
            r#"(id: "fond-{who}-{whom}", components: {{"Regard": {{"who": Signal(Entity("{who}")), "whom": Signal(Entity("{whom}")), "warmth": Int({warmth})}}}}),"#
        )
    };
    let kept = scene
        .work_add(&fond("dwarf-0", "dwarf-2", 900))
        .work_add(&fond("dwarf-1", "dwarf-2", 900))
        .work_add(&fond("dwarf-1", "dwarf-0", 950))
        .work_add(&fond("dwarf-2", "dwarf-0", 950));
    assert_eq!(tried(&kept), (false, true));
}

#[test]
fn a_dwarf_seen_leaves_what_it_would_pay_more_for_caught() {
    // The second's goblet lies by the first, who cares for no one; the
    // second stands beside it. Caught for sure, it would pay the goblet's
    // worth and the fine, dearer to it than the goblet: it leaves it
    // (D-300). Before, the fine of a cheap thing came to nothing, and
    // what it paid back its owner was not weighed at all.
    // Thieves are seldom convicted, but one seen is caught for sure.
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .theft_seldom_convicted()
        .theft_care(0);
    let near = scene.line("dwarf-1").to_string();
    let moved = near.replacen("at: (28, 12)", "at: (17, 13)", 1);
    let seen = Scene(scene.0.replacen(&near, &moved, 1));
    let world = seen.play(300);
    let link = value(&world, "Attached", seen.slot("goblet")).unwrap();
    assert_ne!(link[0], seen.slot("backpack-0"));
    assert_eq!(justice(&world).0, 10);
}

#[test]
fn the_pick_a_dwarf_digs_with_taken_up_again_is_not_stolen_again() {
    // The first's hand took the second's goblet up off the floor: a
    // theft; but not if it is the tool the first digs with, stolen once
    // and set down to eat, taken up again each time (D-307).
    let thefts = |tool: &str| {
        let scene = Scene::new("theft")
            .theft_goblet((16, 12))
            .with("dwarf-0", "Mind", "tool", tool)
            .theft_taken("None");
        justice(&scene.play_with(1, &["society"])).0
    };
    assert_eq!(thefts(r#"Signal(Entity("pick-0"))"#), 1);
    assert_eq!(thefts(r#"Signal(Entity("goblet"))"#), 0);
}

#[test]
fn a_pick_another_now_owns_is_no_longer_a_dwarfs_tool() {
    // The first holds its own pick, but its tool is the second's, which
    // it remembers as its own: passed on since, say. It takes the one in
    // its hand for its tool (D-308). Before, it kept the other's, out of
    // its reach, and made do with none.
    let scene = Scene::new("theft")
        .with("dwarf-0", "Mind", "tool", r#"Signal(Entity("pick-1"))"#)
        .with(
            "dwarf-1-knows-pick-1",
            "Recall",
            "who",
            r#"Signal(Entity("dwarf-0"))"#,
        );
    let world = scene.play_with(2, &["tasks", "think"]);
    let mind = value(&world, "Mind", scene.slot("dwarf-0")).unwrap();
    // Its tool's slot: the Mind's eighth word, the task, working, paid,
    // price, aid (two words) and make before it.
    assert_eq!(mind[7], scene.slot("pick-0"));
}

#[test]
fn the_judge_tries_a_debtor_and_rules_it_work_the_debt_off() {
    // The first owes the colony 30 past the limit a term, accused; the
    // second is judge, caring a third of the way from the least to the
    // most and cool to it: no mercy enough to dismiss it, so it is to work
    // the debt off (D-330).
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-0")), "victim": Signal(None), "thing": Signal(None), "worth": Int(30), "seen": Int(1)}}),"#;
    let scene = Scene::new("theft")
        .work_add(crime)
        .with("dwarf-0", "Account", "balance", "Int(-30)")
        .with("colony", "Polity", "judge", r#"Signal(Entity("dwarf-1"))"#);
    let (world, tried) = scene.play_until(600, |world| values(world, "Crime").is_empty());
    assert!(tried);
    let account = value(&world, "Account", scene.slot("dwarf-0")).unwrap();
    assert_eq!(account[8], 1, "sentenced to work it off");
    assert_eq!(justice(&world).1, 1);
}

#[test]
fn a_thief_with_its_pack_full_and_its_pick_in_hand_gives_the_thing_back_all_the_same() {
    // Tried already, the second's goblet in its pack, which has no place
    // more. Before, it held its pick to the full pack for good, its hand
    // never free, and died of thirst (D-525).
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-0")), "victim": Signal(Entity("dwarf-1")), "thing": Signal(Entity("goblet")), "worth": Int(30), "seen": Int(0)}}),"#;
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .with(
            "goblet",
            "Attached",
            "to",
            r#"Signal(Entity("backpack-0"))"#,
        )
        .with("goblet", "Attached", "how", &format!("Int({INSIDE})"))
        .with("backpack-0", "Container", "capacity", "Int(3)")
        .work_add(crime);
    let goblet = scene.slot("goblet");
    let down = |world: &World| value(world, "Attached", goblet).unwrap()[2] == LOOSE;
    assert!(!down(&scene.play(0)));
    assert!(scene.play_until(120, down).1, "given back");
}
