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

/// The words of a `Fighter` told of here.
const SIDE: usize = 1;
const ENDED: usize = 4;
const FOE: usize = 5;
const ACT: usize = 7;
const LANDS: usize = 9;
const WHAT: usize = 11;
const STRUCK: usize = 14;
const HARM: usize = 15;

impl Scene {
    /// The scene with `who` in a fight over a quarrel already, on `side`, at
    /// `foe`.
    fn at_blows(self, who: &str, side: u32, foe: &str) -> Self {
        let line = self.line(who).to_string();
        let fighter = format!(
            r#"components: {{"Fighter": {{"fight": Int(9), "side": Int({side}), "over": Int(17), "began": Int(0), "foe": Signal(Entity("{foe}"))}}, "#
        );
        let with = line.replacen("components: {", &fighter, 1);
        Self(self.0.replacen(&line, &with, 1))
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
        .at_blows("dwarf-2", 2, "dwarf-1")
        .minds_regard("dwarf-3", "dwarf-2", 600);
    let slots = ["dwarf-0", "dwarf-1", "dwarf-2", "dwarf-3"].map(|id| scene.slot(id));
    let (world, _) = fought(&scene);
    let all = fighters(&world);
    let sides = slots.map(|slot| all.get(&slot).map(|words| words[SIDE]));
    assert_eq!(sides, [Some(1), Some(1), Some(2), Some(2)]);
    // Each is at one of the other side.
    for words in all.values() {
        assert_ne!(all[&words[FOE]][SIDE], words[SIDE]);
    }
    // One nobody there is dear to stands by.
    assert!(!all.contains_key(&scene.slot("dwarf-4")));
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
