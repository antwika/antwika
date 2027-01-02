//! Fights of two, of bands, and with whatever lies about (D-584).

use super::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The moves of a fight by their numbers, as `content/moves.ron` lists them.
const PUNCH: u32 = 1;
const KICK: u32 = 2;
const LUNGE: u32 = 3;
const BITE: u32 = 4;
const SWING: u32 = 5;
const GRAB: u32 = 6;
const THROW: u32 = 7;
const WEAVE: u32 = 8;
const REEL: u32 = 9;

/// How much one means it: to tease, to hurt, to kill (D-655).
const TEASE: u32 = 1;
const HURT: u32 = 2;
const KILL: u32 = 3;

/// The words of a `Fighter` told of here.
const SIDE: usize = 1;
const ENDED: usize = 4;
const FOE: usize = 5;
const ACT: usize = 7;
const LANDS: usize = 9;
const WHAT: usize = 11;
const STRUCK: usize = 14;
const HARM: usize = 15;
const INTENT: usize = 17;
const MEANT: usize = 18;
const WAY: usize = 21;

impl Scene {
    /// The scene with `who` in a fight over a quarrel already, on `side`, at
    /// `foe`.
    fn at_blows(self, who: &str, side: u32, foe: &str) -> Self {
        self.meaning(who, side, foe, HURT)
    }

    /// The same, meaning it so much.
    fn meaning(self, who: &str, side: u32, foe: &str, intent: u32) -> Self {
        let line = self.line(who).to_string();
        let fighter = format!(
            r#"components: {{"Fighter": {{"fight": Int(9), "side": Int({side}), "over": Int(17), "began": Int(0), "intent": Int({intent}), "meant": Int({intent}), "sees": Int(25), "foe": Signal(Entity("{foe}"))}}, "#
        );
        let with = line.replacen("components: {", &fighter, 1);
        Self(self.0.replacen(&line, &with, 1))
    }

    /// The scene with `who`, in a fight already, going about it that `way`, with `more`.
    fn way(self, who: &str, way: u32, more: &str) -> Self {
        let line = self.line(who).to_string();
        let with = format!(r#""Fighter": {{"way": Int({way}){more}, "#);
        let after = line.replacen(r#""Fighter": {"#, &with, 1);
        assert_ne!(line, after);
        Self(self.0.replacen(&line, &after, 1))
    }

    /// The scene with nothing in the hands of `who`, whose pick is not.
    fn bare_handed(self, pick: &str, who: &str) -> Self {
        let line = self.line(pick).to_string();
        let held = format!(r#""to": Signal(Entity("{who}-hand-1")), "how": Int({HELD})"#);
        assert!(line.contains(&held), "{line}");
        let within = who.replace("dwarf", "backpack");
        let kept = format!(r#""to": Signal(Entity("{within}")), "how": Int({INSIDE})"#);
        Self(self.0.replacen(&line, &line.replacen(&held, &kept, 1), 1))
    }
}

fn fighters(world: &World) -> BTreeMap<u32, Vec<u32>> {
    values(world, "Fighter").into_iter().collect()
}

/// The scene played till the fight is over: who was in it at the end, and the
/// moves each made.
fn fought(scene: &Scene) -> (World, BTreeMap<u32, BTreeSet<u32>>) {
    let made: RefCell<BTreeMap<u32, BTreeSet<u32>>> = RefCell::default();
    let (world, over) = scene.play_until(400, |world| {
        let all = fighters(world);
        for (slot, words) in &all {
            let mut made = made.borrow_mut();
            made.entry(*slot).or_default().insert(words[ACT]);
        }
        all.values().any(|words| words[ENDED] > 0)
    });
    assert!(over, "{:?}", fighters(&world));
    (world, made.into_inner())
}

#[test]
fn two_who_fight_strike_weave_and_stagger_where_they_stand() {
    let scene = Scene::new("minds-pair")
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let (world, made) = fought(&scene);
    let all = fighters(&world);
    assert_eq!(all.len(), 2);
    let moves: BTreeSet<u32> = made.values().flatten().copied().collect();
    assert!(moves.contains(&WEAVE) && moves.contains(&REEL), "{moves:?}");
    // Each with its pick in hand, which it strikes with, or its boots.
    assert!(
        moves.contains(&SWING) && !moves.contains(&THROW),
        "{moves:?}"
    );
    for words in all.values() {
        assert!(words[ENDED] > 60 && words[STRUCK] > 0, "{words:?}");
        assert!(words[HARM] >= words[STRUCK], "{words:?}");
    }
    // It is over for both at once, and they do as before.
    let ends: BTreeSet<u32> = all.values().map(|words| words[ENDED]).collect();
    assert_eq!(ends.len(), 1);
}

#[test]
fn bands_fight_each_other_and_a_friend_takes_a_side() {
    // Two against one, till the friend of the one alone sees it.
    let scene = Scene::new("camp")
        .at_blows("dwarf-0", 1, "dwarf-2")
        .at_blows("dwarf-1", 1, "dwarf-2")
        .at_blows("dwarf-2", 2, "dwarf-1");
    // All are fond of each other alike, but one is fonder of the one alone.
    let fond = scene.line("regard-3-2").to_string();
    assert!(fond.contains("Int(150)"), "{fond}");
    let fonder = fond.replace("Int(150)", "Int(600)");
    let scene = Scene(scene.0.replacen(&fond, &fonder, 1));
    let slots = ["dwarf-0", "dwarf-1", "dwarf-2", "dwarf-3"].map(|id| scene.slot(id));
    let (world, _) = fought(&scene);
    let all = fighters(&world);
    let sides = slots.map(|slot| all.get(&slot).map(|words| words[SIDE]));
    assert_eq!(sides, [Some(1), Some(1), Some(2), Some(2)]);
    // Each is at one of the other side.
    for words in all.values() {
        assert_ne!(all[&words[FOE]][SIDE], words[SIDE]);
    }
    // One to whom none of them is dearer than the others stands by.
    assert!(!all.contains_key(&scene.slot("dwarf-4")));
}

#[test]
fn one_that_cheers_may_go_for_whom_it_cannot_stand() {
    // D-600: three who cannot stand either of the two at blows, and so are no
    // fonder of the one than of the other.
    let camp = Scene::new("camp");
    let ids = (2..5).flat_map(|who| [0, 1].map(|foe| format!("regard-{who}-{foe}")));
    let hate = ids.fold(camp.0.clone(), |text, id| {
        let line = camp.line(&id).to_string();
        text.replacen(&line, &line.replace("Int(150)", "Int(-700)"), 1)
    });
    // Another thing in the world, and the draws are others: one of few does.
    let joined = (0..12).any(|more| {
        let scene = (0..more).fold(Scene(hate.clone()), |scene, at| {
            scene.work_add(&format!(
                r#"(id: "more-{at}", components: {{"Smell": {{}}}}),"#
            ))
        });
        let scene = scene
            .at_blows("dwarf-0", 1, "dwarf-1")
            .at_blows("dwarf-1", 2, "dwarf-0");
        let (world, _) = fought(&scene);
        fighters(&world).len() > 2
    });
    assert!(joined);
}

#[test]
fn one_with_nothing_in_its_hands_takes_up_a_stone_and_throws_it() {
    let stone = |id: &str, x: i32, y: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        )
    };
    let bare = Scene::new("minds-pair")
        .bare_handed("pick-0", "dwarf-0")
        .bare_handed("pick-1", "dwarf-1")
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let (_, made) = fought(&bare);
    let moves: BTreeSet<u32> = made.values().flatten().copied().collect();
    let own = [PUNCH, KICK, LUNGE, BITE];
    assert!(
        own.iter().filter(|it| moves.contains(it)).count() >= 3,
        "{moves:?}"
    );
    assert!(![SWING, GRAB, THROW].iter().any(|it| moves.contains(it)));
    // With stones about, and the other a few steps off, it takes one up, and
    // lets fly: the stone comes down where the other stands.
    let apart = Scene(bare.0.replace("at: (17, 12)", "at: (20, 12)"));
    let scene = (15..22).fold(apart, |scene, x| {
        let scene = scene.work_add(&stone(&format!("stone-{x}-n"), x, 11));
        scene.work_add(&stone(&format!("stone-{x}-s"), x, 13))
    });
    let throwing = |world: &World| {
        let mut all = fighters(world).into_iter();
        all.find(|(_, words)| words[ACT] == THROW && world.tick() == u64::from(words[LANDS]) + 1)
    };
    let (world, threw) = scene.play_until(300, |world| throwing(world).is_some());
    assert!(threw, "{:?}", fighters(&world));
    let (_, words) = throwing(&world).unwrap();
    let link = value(&world, "Attached", words[WHAT]).unwrap();
    let tile = value(&world, "Tile", words[WHAT]).unwrap();
    let foe = value(&world, "Walker", words[FOE]).unwrap();
    assert_eq!(link[2], LOOSE);
    assert!(tile[0].abs_diff(foe[0]) <= 1 && tile[1].abs_diff(foe[1]) <= 1);
}

#[test]
fn those_by_a_brawl_let_their_work_be_and_get_out_of_its_way() {
    // D-600: five founders close by, two of them at blows.
    const DOES: usize = 1;
    let scene = Scene::new("camp")
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let others = ["dwarf-2", "dwarf-3", "dwarf-4"].map(|id| scene.slot(id));
    let log: RefCell<Vec<(u64, u32, u32, u32)>> = RefCell::default();
    let (world, over) = scene.play_until(600, |world| {
        let by: BTreeMap<u32, Vec<u32>> = values(world, "Witness").into_iter().collect();
        let fights = fighters(world);
        let at = |slot: u32| {
            let walker = value(world, "Walker", slot).unwrap();
            (walker[0].cast_signed(), walker[1].cast_signed())
        };
        for slot in others {
            let far = |foe: &u32| {
                let (a, b) = (at(slot), at(*foe));
                a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
            };
            let far = fights.keys().map(far).min().unwrap_or(99);
            let does = by.get(&slot).map_or(0, |words| words[DOES]);
            log.borrow_mut().push((world.tick(), slot, does, far));
        }
        by.is_empty() && fights.values().all(|words| words[ENDED] > 0)
    });
    let log = log.into_inner();
    assert!(over, "{:?}", fighters(&world));
    for slot in others {
        let own: Vec<_> = log.iter().filter(|it| it.1 == slot).collect();
        // It sees it from the first, and is at it till a while after.
        let by = own.iter().filter(|it| it.2 > 0).count();
        assert!(by > 60, "{slot}: {own:?}");
        // Out of its way but for a moment at a time.
        let close = own.iter().filter(|it| it.2 > 0 && it.3 < 2).count();
        assert!(close * 4 < by, "{slot}: {close} of {by} {own:?}");
    }
}

#[test]
fn those_who_brawl_are_on_their_feet_all_the_time_and_not_on_one_tile() {
    // D-601: round each other, back and at it again, and thrown about.
    let scene = Scene::new("camp")
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let two = ["dwarf-0", "dwarf-1"].map(|id| scene.slot(id));
    let log: RefCell<Vec<[(u32, u32); 2]>> = RefCell::default();
    let (world, over) = scene.play_until(400, |world| {
        let at = two.map(|slot| value(world, "Walker", slot).unwrap());
        log.borrow_mut().push(at.map(|words| (words[0], words[1])));
        fighters(world).values().all(|words| words[ENDED] > 0)
    });
    assert!(over, "{:?}", fighters(&world));
    let log = log.into_inner();
    let pairs = log.windows(2);
    let steps = pairs.map(|two| (0..2).filter(|&who| two[0][who] != two[1][who]).count());
    let steps: usize = steps.sum();
    // One each second of each at the least.
    assert!(steps * 15 > log.len() * 2, "{steps} in {} ticks", log.len());
    let same = log.iter().filter(|at| at[0] == at[1]).count();
    // (A tenth before a step took a tick longer: they pass each other.)
    assert!(same * 8 < log.len(), "{same} of {}", log.len());
}

#[test]
fn one_that_slipped_sits_on_the_floor_a_moment_and_gets_up() {
    // D-604: it goes nowhere while it sits, and then on.
    const SITS: u32 = 3;
    let scene = Scene::new("camp");
    let slipped = r#"(id: "slipped", components: {"Note": {"who": Signal(Entity("dwarf-2")), "what": Int(15), "when": Int(0), "amount": Int(1)}}),"#;
    let scene = scene.work_add(slipped);
    let who = scene.slot("dwarf-2");
    let log: RefCell<Vec<(bool, Vec<u32>)>> = RefCell::default();
    scene.play_until(200, |world| {
        let how = value(world, "Stride", who).map_or(0, |words| words[0]);
        let walker = value(world, "Walker", who).unwrap();
        log.borrow_mut().push((how == SITS, walker[..3].to_vec()));
        false
    });
    let log = log.into_inner();
    let sat: Vec<&Vec<u32>> = log.iter().filter(|it| it.0).map(|it| &it.1).collect();
    assert!((20..180).contains(&sat.len()), "{}", sat.len());
    let first = log.iter().position(|it| it.0).unwrap_or(99);
    assert!(first < 4, "{first}");
    let then = log[first..first + 20].iter().map(|it| &it.1[..2]);
    let places: BTreeSet<&[u32]> = then.collect();
    assert!(places.len() <= 2, "{places:?}");
}

#[test]
fn what_lies_where_they_brawl_is_knocked_about() {
    // D-601: stones all about two with their picks in hand, who take none up.
    let stone = |x: i32, y: i32, more: &str| {
        format!(
            r#"(id: "stone-{x}-{y}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}{more}}}),"#,
            kind_number("stone")
        )
    };
    let scene = Scene::new("minds-pair");
    let at = (14..20).flat_map(|x| (11..14).map(move |y| (x, y)));
    let strewn = |scene: Scene, more: &str| {
        at.clone()
            .fold(scene, |scene, (x, y)| scene.work_add(&stone(x, y, more)))
    };
    let moved = |scene: &Scene| {
        let slots = at
            .clone()
            .map(|(x, y)| (scene.slot(&format!("stone-{x}-{y}")), (x, y)));
        let world = scene.play(150);
        slots
            .filter(|&(slot, (x, y))| {
                // Elsewhere, or come to lie in one heap with another.
                let tile = value(&world, "Tile", slot);
                tile.is_none_or(|it| (it[0] as i32, it[1] as i32) != (x, y))
            })
            .count()
    };
    let fight = scene
        .clone()
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let (calm, brawl) = (moved(&strewn(scene, "")), moved(&strewn(fight.clone(), "")));
    assert!(brawl >= calm + 3, "{brawl} moved, against {calm}");
    // But what is built where it stands is left standing (D-717).
    assert_eq!(moved(&strewn(fight, r#", "Torch": {}"#)), 0);
}

/// The word of a `Shaken` that says from when it has been well away.
const OFF: usize = 9;

#[test]
fn one_that_means_it_less_comes_to_mean_it_as_much_or_gives_in() {
    // D-655: one would kill and one but tease, over some draws.
    let ends: BTreeSet<(u32, bool)> = (0..8)
        .map(|more| {
            let scene = (0..more).fold(Scene::new("minds-pair"), |scene, at| {
                scene.work_add(&format!(
                    r#"(id: "more-{at}", components: {{"Smell": {{}}}}),"#
                ))
            });
            let scene = scene
                .meaning("dwarf-0", 1, "dwarf-1", KILL)
                .meaning("dwarf-1", 2, "dwarf-0", TEASE);
            let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
            let (world, _) = scene.play_until(60, |world| {
                let it = &fighters(world)[&other];
                it[WAY] > 0 || it[INTENT] > TEASE
            });
            let all = fighters(&world);
            assert_eq!(all[&one][INTENT], KILL);
            assert_eq!(all[&other][MEANT], TEASE);
            (all[&other][WAY], all[&other][INTENT] == KILL)
        })
        .collect();
    assert!(ends.contains(&(0, true)) && ends.len() > 1, "{ends:?}");
    assert!(
        ends.iter().all(|&(way, rose)| rose == (way == 0)),
        "{ends:?}"
    );
}

#[test]
fn a_tease_is_soon_over_and_does_little_and_one_to_kill_goes_on() {
    let of = |intent| {
        let scene = Scene::new("minds-pair")
            .meaning("dwarf-0", 1, "dwarf-1", intent)
            .meaning("dwarf-1", 2, "dwarf-0", intent);
        let (world, over) = scene.play_until(900, |world| {
            fighters(world).values().any(|words| words[ENDED] > 0)
        });
        assert!(over);
        let all = fighters(&world);
        let harm: u32 = all.values().map(|words| words[HARM]).sum();
        (all.values().map(|words| words[ENDED]).max().unwrap(), harm)
    };
    let (tease, kill) = (of(TEASE), of(KILL));
    assert!(tease.0 < 200 && tease.1 * 4 < kill.1, "{tease:?} {kill:?}");
}

#[test]
fn a_fight_over_they_go_well_away_from_there_and_are_shaken_for_long() {
    // D-658, D-660: in the camp, where there is somewhere to go.
    let scene = Scene::new("camp")
        .at_blows("dwarf-0", 1, "dwarf-1")
        .at_blows("dwarf-1", 2, "dwarf-0");
    let two = ["dwarf-0", "dwarf-1"].map(|id| scene.slot(id));
    let (world, off) = scene.play_until(1000, |world| {
        let all = two.map(|slot| value(world, "Shaken", slot));
        all.iter()
            .all(|it| it.as_ref().is_some_and(|it| it[OFF] > 0))
    });
    assert!(off);
    for slot in two {
        let shaken = value(&world, "Shaken", slot).unwrap();
        let walker = value(&world, "Walker", slot).unwrap();
        assert!(shaken[0] >= 200, "{shaken:?}");
        let far = walker[0]
            .abs_diff(shaken[4])
            .max(walker[1].abs_diff(shaken[5]));
        assert!(far >= 9, "{far} {shaken:?} {walker:?}");
    }
}

#[test]
fn one_stolen_from_goes_for_the_thief_and_gives_it_what_it_deserves() {
    // D-657: two blows and that is that, or the thief strikes back.
    const PUNISHED: u32 = 42;
    let scene = Scene::new("camp");
    let scene = scene.work_add(
        r#"(id: "stolen", components: {"Note": {"who": Signal(Entity("dwarf-1")), "what": Int(20), "other": Signal(Entity("dwarf-0")), "when": Int(1), "amount": Int(6)}}),"#,
    );
    let (one, thief) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    // What the thing was to it, from its own side: a third of all it has.
    let line = scene.line("dwarf-0").to_string();
    let after = line.replacen(
        "components: {",
        r#"components: {"Reckoning": {"of": Signal(Entity("dwarf-1")), "share": Int(300), "knows": Int(2), "until": Int(3000)}, "#,
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &after, 1));
    let (world, over) = scene.play_until(900, |world| {
        fighters(world).get(&one).is_some_and(|it| it[ENDED] > 0)
    });
    assert!(over, "{:?}", fighters(&world));
    let all = fighters(&world);
    assert_eq!(all[&one][FOE], thief);
    assert!(all[&one][STRUCK] <= 4 || all[&one][WAY] == 0, "{all:?}");
    let told = values(&world, "Note")
        .into_iter()
        .any(|(_, it)| it.contains(&PUNISHED));
    assert!(told);
    // It is not after it any more.
    assert!(value(&world, "Reckoning", one).is_none());
}

#[test]
fn what_is_seldom_seen_in_a_fight_is_seen_now_and_then() {
    // D-656: the brow, the beard, headlong, over and round, over some fights of two
    // against one.
    const SELDOM: std::ops::RangeInclusive<u32> = 13..=17;
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut every = 0;
    for more in 0..24 {
        let scene = (0..more).fold(Scene::new("camp"), |scene, at| {
            scene.work_add(&format!(
                r#"(id: "more-{at}", components: {{"Smell": {{}}}}),"#
            ))
        });
        let scene = scene
            .at_blows("dwarf-0", 1, "dwarf-2")
            .at_blows("dwarf-1", 1, "dwarf-2")
            .at_blows("dwarf-2", 2, "dwarf-1");
        let (_, made) = fought(&scene);
        every += 1;
        seen.extend(made.values().flatten().filter(|it| SELDOM.contains(it)));
        if SELDOM.count() == seen.len() {
            break;
        }
    }
    assert_eq!(seen.len(), SELDOM.count(), "{seen:?}");
    // But not all of them at once.
    assert!(every > 1);
}

#[test]
fn a_friend_comforts_one_a_fight_shook() {
    // D-658: a word of one it is fond of, and it is told of.
    const COMFORTED: u32 = 43;
    let scene = Scene::new("camp");
    let line = scene.line("dwarf-2").to_string();
    let shaken = r#"components: {"Shaken": {"depth": Int(900), "most": Int(900), "foe": Signal(Entity("dwarf-4")), "x": Int(18), "y": Int(15), "off": Int(1)}, "#;
    let scene = Scene(
        scene
            .0
            .replacen(&line, &line.replacen("components: {", shaken, 1), 1),
    );
    let word = r#"(id: "word", components: {"Heard": {"who": Signal(Entity("dwarf-2")), "speaker": Signal(Entity("dwarf-3")), "topic": Int(TOPIC), "said": Int(0)}}),"#;
    let word = word.replace("TOPIC", &common_components::speech::CHAT.to_string());
    let scene = scene.work_add(&word);
    let who = scene.slot("dwarf-2");
    let (world, told) = scene.play_until(40, |world| {
        let notes = values(world, "Note").into_iter();
        notes
            .map(|(_, it)| it)
            .any(|it| it[0] == who && it[2] == COMFORTED)
    });
    assert!(told);
    let left = value(&world, "Shaken", who).unwrap()[0];
    assert!(u64::from(left) + world.tick() / 15 < 900, "{left}");
}

/// The scene `name` as of a world of its own, the `nth`: whatever is drawn is drawn anew.
fn other(name: &str, nth: u32) -> Scene {
    (0..nth).fold(Scene::new(name), |scene, at| {
        scene.work_add(&format!(
            r#"(id: "more-{at}", components: {{"Smell": {{}}}}),"#
        ))
    })
}

#[test]
fn a_theft_is_known_to_whom_it_was_from_who_weighs_what_was_taken() {
    // D-657: told of the tick before, and not all of them go after the thief.
    let stolen = r#"(id: "stolen", components: {"Note": {"who": Signal(Entity("dwarf-1")), "what": Int(20), "other": Signal(Entity("dwarf-0")), "when": Int(1), "amount": Int(6)}}),"#;
    let known: Vec<Option<Vec<u32>>> = (0..12)
        .map(|nth| {
            let scene = other("minds-pair", nth).work_add(stolen);
            let world = scene.play_with(4, &["melee"]);
            value(&world, "Reckoning", scene.slot("dwarf-0")).inspect(|it| {
                // Of whom, and how much of all it has: of its pick and its clothes.
                assert_eq!(it[0], scene.slot("dwarf-1"));
                assert!((1..1000).contains(&it[2]), "{it:?}");
            })
        })
        .collect();
    let some = known.iter().flatten().count();
    assert!(0 < some && some < 12, "{known:?}");
}

#[test]
fn a_thief_punished_strikes_back_now_and_then() {
    // D-657: and then they brawl over it.
    let back = (0..40).any(|nth| {
        let scene = other("camp", nth).at_blows("dwarf-0", 1, "dwarf-1");
        let scene = scene.at_blows("dwarf-1", 2, "dwarf-0");
        let scene = scene
            .way("dwarf-0", 1, ", \"deals\": Int(3)")
            .way("dwarf-1", 2, "");
        let thief = scene.slot("dwarf-1");
        let brawls = |world: &World| fighters(world).get(&thief).is_some_and(|it| it[WAY] == 0);
        scene.play_until(60, brawls).1
    });
    assert!(back);
}

#[test]
fn one_that_runs_from_a_fight_gets_away_from_all_of_them() {
    // While a friend of it fights on, or it would be over.
    let scene = Scene::new("camp")
        .at_blows("dwarf-0", 1, "dwarf-2")
        .at_blows("dwarf-1", 2, "dwarf-0")
        .at_blows("dwarf-2", 2, "dwarf-0")
        .way("dwarf-1", 4, "");
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let (world, away) = scene.play_until(200, |world| {
        let [a, b] = [one, other].map(|slot| value(world, "Walker", slot).unwrap());
        a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])) >= 3
    });
    assert!(away, "{:?}", fighters(&world));
}

#[test]
fn one_that_would_have_killed_may_let_one_be_that_has_given_in() {
    let spared = (0..12).any(|nth| {
        let scene = other("camp", nth)
            .meaning("dwarf-0", 1, "dwarf-1", KILL)
            .meaning("dwarf-1", 2, "dwarf-0", TEASE)
            .way("dwarf-1", 3, "");
        let one = scene.slot("dwarf-0");
        let hurts = |world: &World| {
            fighters(world)
                .get(&one)
                .is_some_and(|it| it[INTENT] == HURT)
        };
        scene.play_until(200, hurts).1
    });
    assert!(spared);
}

#[test]
fn to_lose_a_hand_shakes_one_with_no_fight_about_it() {
    let scene = Scene::new("minds-pair").work_add(
        r#"(id: "lost", components: {"Note": {"who": Signal(Entity("dwarf-0")), "what": Int(40), "other": Signal(None), "when": Int(1)}}),"#,
    );
    let world = scene.play_with(4, &["melee"]);
    let shaken = value(&world, "Shaken", scene.slot("dwarf-0")).unwrap();
    assert!(shaken[0] > 0 && shaken[OFF] > 0, "{shaken:?}");
    assert!(value(&world, "Shaken", scene.slot("dwarf-1")).is_none());
}
