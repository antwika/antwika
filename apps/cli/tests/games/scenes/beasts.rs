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
        let none = ["stalker", "tortoise", "troll", "moth", "crab"]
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
    pub(super) fn hollowed(self) -> Self {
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

impl Scene {
    /// The land above with only `breeds` coming to it, each sure to.
    fn roamed(self, breeds: &[&str]) -> Self {
        let odds = |scene: Self, breed: &str| {
            let sure = if breeds.contains(&breed) { 1000 } else { 0 };
            let breed = format!("breed-{breed}");
            scene.with(&breed, "Breed", "odds", &format!("Int({sure})"))
        };
        ["hare", "fox", "bear"].into_iter().fold(self, odds)
    }

    /// The scene with its seasons so many ticks each.
    fn seasons(self, lasts: u32) -> Self {
        let sky = r#""sky": 1"#;
        assert!(self.0.contains(sky));
        Self(
            self.0
                .replacen(sky, &format!(r#"{sky}, "season_lasts": {lasts}"#), 1),
        )
    }
}

/// Where each creature is, and what it is.
fn about(world: &World) -> Vec<(u32, u32, (i32, i32))> {
    let all = beasts(world).into_iter().filter_map(|(slot, _)| {
        let walker = value(world, "Walker", slot)?;
        let at = (walker[0].cast_signed(), walker[1].cast_signed());
        Some((value(world, "Species", slot)?[0], slot, at))
    });
    all.collect()
}

#[test]
fn the_seasons_come_round_and_winter_freezes_the_pools() {
    // D-662: told on an entity of its own; ice while it is winter, no longer.
    let scene = Scene::new("camp").seasons(40);
    let iced = |world: &World| values(world, "Ice").len();
    let season = |world: &World| values(world, "Season").remove(0).1;
    let [spring, winter, again] = [20, 125, 165].map(|ticks| scene.play(ticks));
    assert_eq!((season(&spring)[0], iced(&spring)), (0, 0));
    assert!(season(&winter)[0] == 3 && iced(&winter) > 0);
    assert_eq!((season(&again)[0], iced(&again)), (0, 0));
    // The first comes after none, and is all there; the next spring comes slowly.
    assert_eq!((season(&spring)[1], season(&again)[1]), (100, 0));
}

#[test]
fn winter_in_the_open_sinks_a_dwarf_as_no_summer_does() {
    // D-662: the same camp, left standing, in a winter and with no seasons.
    let mood = |lasts: u32| {
        let world = Scene::new("camp").seasons(lasts).play_with(600, &["feel"]);
        let moods = values(&world, "Mood").into_iter();
        moods
            .map(|(_, mood)| i64::from(mood[0].cast_signed()))
            .sum::<i64>()
    };
    // A season of 150 ticks: winter from tick 450 to 600.
    assert!(mood(150) < mood(0), "{} {}", mood(150), mood(0));
}

#[test]
fn hares_wander_in_and_bolt_from_dwarves_and_foxes_run_after_them() {
    // D-663: over the edge of the land, none in winter.
    let scene = Scene::new("camp").roamed(&["hare", "fox"]);
    assert!(beasts(&scene.clone().seasons(300).play(905)).is_empty());
    let world = scene.play(905);
    let there = about(&world);
    let [hare, fox] = [5, 6].map(|of| there.iter().find(|it| it.0 == of).unwrap().1);
    let (width, height) = (40, 30);
    for &(.., (x, y)) in &there {
        let in_from = x.min(y).min(width - 1 - x).min(height - 1 - y);
        assert!(in_from <= 3, "over the edge: {x}, {y}");
    }
    // With a fox by it, the hare is off; with a hare by it, the fox is after it.
    let prowl = word("tasks", "prowl");
    let (_, off) = scene.play_until(3000, |world| {
        let mind = |slot| value(world, "Mind", slot).is_some_and(|mind| mind[0] == prowl);
        let at = |slot| {
            about(world)
                .into_iter()
                .find(|it| it.1 == slot)
                .map(|it| it.2)
        };
        let near = at(hare)
            .zip(at(fox))
            .is_some_and(|((x, y), (fx, fy))| x.abs_diff(fx).max(y.abs_diff(fy)) <= 4);
        near && mind(hare) && mind(fox)
    });
    assert!(off, "they meet");
}

#[test]
fn a_bear_sleeps_the_winter_through() {
    // D-663: come in spring, asleep by winter whatever its rest.
    let scene = Scene::new("camp").roamed(&["bear"]).seasons(1000);
    let world = scene.play(905);
    let bear = about(&world)[0].1;
    let world = scene.play(3300);
    let task = value(&world, "Mind", bear).unwrap()[0];
    assert_eq!(task, word("tasks", "sleep"));
}

#[test]
fn moths_come_to_a_light_and_a_crab_sits_till_one_is_by_it() {
    // D-663: two moths, and a torch in the middle of the hall, or one of the trees
    // that glow.
    let torch = r#"(id: "torch", at: (9, 5), components: {"Torch": {}, "Light": {"radius": Int(5), "fuel": Int(9000), "most": Int(9000)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let lit = Scene::new("lair").dens("moth", 2).work_add(torch);
    let (_, drawn) = lit.play_until(2000, |world| {
        let lights: Vec<(i32, i32)> = values(world, "Light")
            .into_iter()
            .filter_map(|(slot, _)| value(world, "Tile", slot))
            .map(|tile| (tile[0].cast_signed(), tile[1].cast_signed()))
            .collect();
        let by = |&(.., (x, y)): &(u32, u32, (i32, i32))| {
            let near = |&(lx, ly): &(i32, i32)| x.abs_diff(lx).max(y.abs_diff(ly)) <= 1;
            lights.iter().any(near)
        };
        let moths = about(world);
        world.tick() > 600 && moths.len() == 2 && moths.iter().all(by)
    });
    assert!(drawn, "both by a light");
    let scene = Scene::new("lair").dens("crab", 1);
    let crab = |world: &World| about(world).first().map(|it| it.2);
    let (one, later) = (scene.play(60), scene.play(200));
    assert!(
        crab(&one).is_some() && crab(&one) == crab(&later),
        "it sits"
    );
}
