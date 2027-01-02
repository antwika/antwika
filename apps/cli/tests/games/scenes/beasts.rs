//! The grand caverns and what lives in them (D-537 to D-539).

use super::minds::noted;
use super::*;

/// Notes the caverns' tests look for, as `chronicle` numbers them.
const FOUND: u32 = 27;
const ATTACKED: u32 = 28;
const SLEW: u32 = 29;
const SLAIN: u32 = 30;

impl Scene {
    /// The lair with only `breed` living there, so many.
    fn dens(self, breed: &str, many: u32) -> Self {
        let told = |scene: Self, breed: &str, field: &str, value: u32| {
            scene.with(
                &format!("breed-{breed}"),
                "Breed",
                field,
                &format!("Int({value})"),
            )
        };
        let none = ["stalker", "tortoise", "troll"]
            .into_iter()
            .fold(self, |scene, one| told(scene, one, "odds", 0));
        [("odds", 1000), ("low", 0), ("least", many), ("most", many)]
            .into_iter()
            .fold(none, |scene, (field, value)| {
                told(scene, breed, field, value)
            })
    }
}

impl Scene {
    /// The lair with a hollow under it, and a stair to that by the dwarves.
    fn hollowed(self) -> Self {
        let scene = self.work_add(
            r#"(id: "stair", at: (2, 7), components: {"Stair": {}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#,
        );
        ["row6", "row7", "row8"]
            .into_iter()
            .fold(scene, |scene, row| {
                scene.with("chunk-0-0-1", "Chunk", row, "Int(65521)")
            })
    }
}

/// The creatures of the caverns, each its slot and its words.
fn beasts(world: &World) -> Vec<(u32, Vec<u32>)> {
    values(world, "Beast").into_iter().collect()
}

/// The things of `kind` that lie about.
fn lying(world: &World, kind: &str) -> usize {
    let kind = kind_number(kind);
    let stacks = values(world, "Stack").into_iter();
    stacks.filter(|(_, stack)| stack[0] == kind).count()
}

#[test]
fn a_cavern_seen_is_found_and_blooms_and_what_lives_there_comes_out() {
    // D-538: nothing of a cavern is there till a dwarf sees into it.
    let scene = Scene::new("lair").dens("tortoise", 2);
    let world = scene.play(1);
    assert!(beasts(&world).is_empty());
    let (cavern, finder) = (scene.slot("cavern-0"), scene.slot("dwarf-0"));
    let world = scene.play(40);
    let fields = value(&world, "Cavern", cavern).unwrap();
    assert!(fields[7] > 0, "found: {fields:?}");
    assert!(noted(&world, finder, FOUND, cavern) || noted(&world, finder + 30, FOUND, cavern));
    // Two of them, whole and alive, none in the dwarves' laps, with nobody's
    // word of their coming.
    let there = beasts(&world);
    assert_eq!(there.len(), 2);
    for (slot, _) in &there {
        assert!(value(&world, "Mind", *slot).is_some());
        assert!(!noted(&world, *slot, 13, u32::MAX), "no migrant");
    }
    // What grows there: trees that glow, and food.
    let trees = values(&world, "Tree").into_iter();
    let glowing = trees.filter(|(slot, _)| value(&world, "Light", *slot).is_some());
    assert!(glowing.count() > 0);
    assert!(lying(&world, "mushroom") + lying(&world, "puffball") + lying(&world, "glowmoss") > 0);
    // A gentle one gladdens who sees it, and harms nobody.
    let world = scene.play(900);
    let there = beasts(&world);
    assert_eq!(there.len(), 2);
    // Filled, they draw on the earth no more: they must eat and drink.
    assert!(there.iter().all(|(slot, _)| {
        value(&world, "Grow", *slot).is_none() && value(&world, "Seep", *slot).is_none()
    }));
    assert!(
        !values(&world, "Note")
            .iter()
            .any(|(_, note)| note[2] == ATTACKED)
    );
}

#[test]
fn a_fierce_creature_goes_for_a_dwarf_that_fights_it_or_dies() {
    // D-539: it bites, and one with a pick and the heart for it strikes back.
    let scene = Scene::new("lair").dens("stalker", 1);
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let told = |world: &World, what: u32| {
        let notes = values(world, "Note").into_iter();
        notes.filter(|(_, note)| note[2] == what).count()
    };
    let (world, bitten) = scene.play_until(3000, |world| told(world, ATTACKED) > 0);
    assert!(bitten, "it went for one of them");
    let beast = beasts(&world)[0].0;
    // By a move of a fight, on a side of its own (D-584).
    let fighter = value(&world, "Fighter", beast).unwrap();
    assert!(fighter[1] != 0 && fighter[2] == ATTACKED && fighter[14] > 0);
    assert!(noted(&world, one, ATTACKED, beast) || noted(&world, other, ATTACKED, beast));
    // Bold, both of them, they fell it; its hides are left in the end.
    let bold = ["dwarf-0", "dwarf-1"]
        .into_iter()
        .fold(scene.clone(), |scene, dwarf| {
            scene.with(dwarf, "Temper", "work", "Int(900)")
        });
    let (world, slain) = bold.play_until(4000, |world| told(world, SLEW) > 0);
    assert!(slain, "they fought it off: {:?}", values(&world, "Note"));
    let felled = world.tick();
    let (world, gone) = bold.play_until(7000, |world| {
        world.tick() > felled && beasts(world).is_empty()
    });
    assert!(gone && lying(&world, "leather") > 0);
    // Three, fiercer than any dwarf can stand, kill one, and it is told once, not by each.
    let scene = Scene::new("lair").dens("stalker", 3);
    let deadly = scene.with("breed-stalker", "Breed", "harm", "Int(400)");
    let (world, killed) = deadly.play_until(4000, |world| told(world, SLAIN) > 0);
    assert!(killed, "{:?}", values(&world, "Note"));
    let notes = values(&world, "Note").into_iter().map(|(_, note)| note);
    let slain: Vec<u32> = notes.filter(|it| it[2] == SLAIN).map(|it| it[0]).collect();
    let once: std::collections::BTreeSet<&u32> = slain.iter().collect();
    assert_eq!(slain.len(), once.len(), "{slain:?}");
}

#[test]
fn a_dwarf_with_no_pick_runs_from_a_creature_down_the_stairs() {
    // D-539: a hollow under the hall, a stair to it by the dwarves.
    let scene = Scene::new("lair").dens("stalker", 1).hollowed();
    let scene = ["dwarf-0", "dwarf-1"]
        .into_iter()
        .fold(scene, |scene, dwarf| {
            scene
                .with(dwarf, "Temper", "work", "Int(0)")
                .with(dwarf, "Temper", "care", "Int(0)")
        });
    // It runs, and is below soon after: it need not run on once there.
    let dwarves = ["dwarf-0", "dwarf-1"].map(|dwarf| scene.slot(dwarf));
    let flee = word("tasks", "flee");
    let ran_from = std::cell::Cell::new(None);
    let ran = |world: &World| {
        let tick = world.tick();
        dwarves.iter().any(|&dwarf| {
            let mind = value(world, "Mind", dwarf).unwrap();
            if mind[0] == flee && value(world, "Walker", dwarf).unwrap()[6] == 0 {
                ran_from.set(Some((dwarf, tick)));
            }
            let level = value(world, "Walker", dwarf).unwrap()[6];
            let ran = ran_from.get();
            level == 1 && ran.is_some_and(|(who, since)| who == dwarf && tick < since + 60)
        })
    };
    let (_, ran) = scene.play_until(4000, ran);
    assert!(ran, "one of them went down the stair from it");
}

#[test]
fn one_dead_on_another_level_is_gone_down_to_and_laid_to_rest() {
    // D-539: one lies dead in the hollow, the other in the hall, who knows
    // of it. Before, it set out and stopped, each tick again, for good.
    let below = r#"(id: "grave", at: (3, 8), components: {"Mark": {"kind": Int(23), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}, "Position": {"x": X(0), "y": Y(0), "z": Int(1)}}),"#;
    let loss = r#"(id: "loss", components: {"Loss": {"who": Signal(Entity("dwarf-1")), "of": Signal(Entity("dwarf-0")), "x": Int(2), "y": Int(6), "z": Int(1), "since": Int(0), "told": Signal(None), "weight": Int(500)}}),"#;
    let scene = Scene::new("lair").hollowed().work_add(below).work_add(loss);
    let line = scene.line("dwarf-0").to_string();
    let lies = line
        .replacen("at: (1, 4)", "at: (2, 6)", 1)
        .replacen(r#""Walker": {"#, r#""Walker": {"z": Int(1), "#, 1)
        .replacen(r#""Position": {"#, r#""Position": {"z": Int(1), "#, 1);
    assert_ne!(line, lies);
    let scene = Scene(scene.0.replacen(&line, &lies, 1)).with(
        "dwarf-0-heart",
        "Health",
        "amount",
        "Int(0)",
    );
    let (body, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let at = |world: &World, who: u32| {
        let walker = value(world, "Walker", who).unwrap();
        (walker[0], walker[1], walker[6])
    };
    let (_, down) = scene.play_until(300, |world| {
        value(world, "Mind", other).unwrap()[0] == word("tasks", "bury") && at(world, other).2 == 1
    });
    assert!(down, "it goes down to it");
    let (_, laid) = scene.play_until(900, |world| at(world, body) == (3, 8, 1));
    assert!(laid, "it lies in its grave");
}
