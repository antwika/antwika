//! Sleep where it is calm, and where it is not (D-502).

use super::*;

/// Whether each of two tired dwarves, whose beds stand side by side, sleeps
/// badly once both are asleep; with `more` added to the scene.
fn restless(more: &str) -> Vec<bool> {
    let mut scene = Scene::new("plan-pair").work_add(more);
    for id in ["dwarf-0", "dwarf-1"] {
        scene = scene.with(id, "Rest", "amount", "Int(100)");
    }
    let slots = ["dwarf-0", "dwarf-1"].map(|id| scene.slot(id));
    let asleep = |world: &World| {
        let sleeps = |&slot: &u32| value(world, "Rest", slot).unwrap()[2] == 1;
        slots.iter().all(sleeps)
    };
    let (world, both) = scene.play_until(600, asleep);
    assert!(both, "both asleep");
    let later = scene.play(world.tick() + 20);
    let lies = slots.map(|slot| value(&later, "Lie", slot).unwrap());
    lies.iter().map(|lie| lie[1] == 1).collect()
}

#[test]
fn a_dwarf_sleeps_badly_beside_a_stranger() {
    assert_eq!(restless(""), [true, true]);
    // Not beside one it is fond of (D-502), though that one may be less so.
    let fond = r#"(id: "fond", components: {"Regard": {"who": Signal(Entity("dwarf-0")), "whom": Signal(Entity("dwarf-1")), "warmth": Int(1000)}}),"#;
    assert_eq!(restless(fond), [false, true]);
}

/// The mood of the first of two dwarves in beds side by side, once it has
/// slept itself out; with `more` added to the scene.
fn woken(more: &str) -> i32 {
    let scene = Scene::new("plan-pair")
        .work_add(more)
        .with("dwarf-0", "Rest", "amount", "Int(100)")
        .with("dwarf-1", "Rest", "amount", "Int(100)");
    let slot = scene.slot("dwarf-0");
    let rested = |world: &World| {
        let rest = value(world, "Rest", slot).unwrap();
        rest[0] >= rest[1]
    };
    let (world, up) = scene.play_until(2000, rested);
    assert!(up, "slept out");
    let world = scene.play(world.tick() + 3);
    value(&world, "Mood", slot).unwrap()[0].cast_signed()
}

#[test]
fn a_dwarf_wakes_the_gladder_beside_a_friend_than_a_stranger() {
    let fond = r#"(id: "fond", components: {"Regard": {"who": Signal(Entity("dwarf-0")), "whom": Signal(Entity("dwarf-1")), "warmth": Int(1000)}}),"#;
    let (stranger, friend) = (woken(""), woken(fond));
    assert!(friend > stranger, "{friend} {stranger}");
}
