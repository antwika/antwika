//! Theft and justice (D-170): a dwarf takes another's thing when what it
//! would gain outweighs the fine as likely as it is to be caught, and
//! its conscience; a theft seen is a crime, and the judge tries the
//! thief: it pays the victim the thing's worth, and the colony the fine.

use super::*;

impl Scene {
    /// The scene with the second dwarf's gold goblet lying at `at`.
    fn theft_goblet(self, (x, y): (i32, i32)) -> Self {
        self.work_add(&format!(
            r#"(id: "goblet", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("gold-goblet")
        ))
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
    // sight.
    let scene = Scene::new("theft").theft_goblet((16, 12));
    let taken = |scene: &Scene| {
        let world = scene.play(300);
        let link = value(&world, "Attached", scene.slot("goblet")).unwrap();
        (link[0] == scene.slot("backpack-0"), justice(&world).0)
    };
    assert_eq!(
        taken(&scene.clone().theft_care(0)),
        (true, 1),
        "taken, unseen"
    );
    // Caring for others as most do, it leaves it.
    assert_eq!(taken(&scene.theft_care(700)), (false, 0));
}

#[test]
fn a_theft_seen_is_a_crime() {
    // The first's hand took the second's goblet, the second beside it.
    let scene = Scene::new("theft").theft_goblet((16, 12));
    let near = scene.line("dwarf-1").to_string();
    let moved = near.replacen("at: (28, 12)", "at: (17, 12)", 1);
    let scene = Scene(scene.0.replacen(&near, &moved, 1));
    let line = scene.line("dwarf-0-hand-1").to_string();
    let from = line.find(r#""Deed": {"#).unwrap();
    let to = from + line[from..].find('}').unwrap() + 1;
    let deed = r#""Deed": {"act": Int(1), "item": Signal(Entity("goblet")), "into": Signal(None), "done": Bool(true), "count": Int(1), "kind": Int(0)}"#;
    let scene = Scene(scene.0.replacen(
        &line,
        &format!("{}{deed}{}", &line[..from], &line[to..]),
        1,
    ));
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
}

#[test]
fn the_judge_tries_a_thief_seen_who_pays_the_victim_and_the_fine() {
    // The first stole the second's goblet, seen; the second is judge.
    let crime = r#"(id: "crime", components: {"Crime": {"thief": Signal(Entity("dwarf-0")), "victim": Signal(Entity("dwarf-1")), "thing": Signal(Entity("goblet")), "worth": Int(30), "seen": Int(1)}}),"#;
    let scene = Scene::new("theft")
        .theft_goblet((16, 12))
        .work_add(crime)
        .with("colony", "Polity", "judge", r#"Signal(Entity("dwarf-1"))"#);
    let (world, tried) = scene.play_until(600, |world| values(world, "Crime").is_empty());
    assert!(tried);
    let balance = |id| value(&world, "Account", scene.slot(id)).unwrap()[0] as i32;
    // The fine a third of its worth, as the colony voted: they care a
    // third of the way from the least to the most a dwarf may.
    assert_eq!((balance("dwarf-0"), balance("dwarf-1")), (-39, 30));
    assert_eq!(
        value(&world, "Owner", scene.slot("goblet")).unwrap()[0],
        scene.slot("dwarf-0")
    );
    assert_eq!(justice(&world).1, 1);
}
