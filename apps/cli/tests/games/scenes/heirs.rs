//! Heirs (D-171): what a dead dwarf owned passes to its living children,
//! and what the colony owed it with it; with no kin, back to the colony.

use super::*;

/// The treasury's two dwarves, the first dead, owed twelve.
fn dead() -> Scene {
    Scene::new("treasury")
        .with("dwarf-0-heart", "Health", "amount", "Int(0)")
        .with("dwarf-0", "Account", "balance", "Int(12)")
}

#[test]
fn a_dead_dwarfs_things_and_what_it_was_owed_pass_to_its_child() {
    // The second is the first's child.
    let kin = r#"(id: "kin", components: {"Kin": {"parent": Signal(Entity("dwarf-0")), "child": Signal(Entity("dwarf-1"))}}),"#;
    let scene = dead().work_add(kin);
    let world = scene.play_with(1, &["society"]);
    let owner = value(&world, "Owner", scene.slot("pick-0")).unwrap()[0];
    assert_eq!(owner, scene.slot("dwarf-1"));
    let balance = |id| value(&world, "Account", scene.slot(id)).unwrap()[0] as i32;
    assert_eq!((balance("dwarf-0"), balance("dwarf-1")), (0, 12));
}

#[test]
fn with_no_kin_living_what_the_dead_owned_is_the_colonys() {
    let scene = dead();
    let world = scene.play_with(1, &["society"]);
    assert!(value(&world, "Owner", scene.slot("pick-0")).is_none());
    assert_eq!(
        value(&world, "Account", scene.slot("dwarf-0")).unwrap()[0],
        0
    );
}
