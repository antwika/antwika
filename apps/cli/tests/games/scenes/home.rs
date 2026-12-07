//! Homes (D-169): at each payday a dwarf with no home buys the finest
//! room it can pay for, or rents one its wage pays the rent of; and a
//! bed in a room another lives in is that one's own.

use super::*;

impl Scene {
    /// The scene with `dwarf` at work for the colony, mining.
    fn home_at_work(self, dwarf: &str) -> Self {
        let line = self.line(dwarf).to_string();
        let changed = line.replacen(
            r#""Mind": {"#,
            &format!(
                r#""Mind": {{"task": Int({}), "working": Bool(true), "#,
                word("tasks", "mine")
            ),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with the room let to `tenant` at `rent` a payday.
    fn home_let(self, tenant: &str, rent: u32) -> Self {
        let line = self.line("door-0").to_string();
        let changed = line.replacen(
            r#""Door": {}"#,
            &format!(r#""Door": {{}}, "Lease": {{"tenant": Signal(Entity("{tenant}")), "rent": Int({rent})}}"#),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with the room's door owned by `owner`.
    fn home_of(self, owner: &str) -> Self {
        let line = self.line("door-0").to_string();
        let changed = line.replacen(
            r#""Door": {}"#,
            &format!(r#""Door": {{}}, "Owner": {{"by": Signal(Entity("{owner}"))}}"#),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }
}

#[test]
fn a_dwarf_with_no_home_rents_a_room_its_wage_pays_for_or_buys_one() {
    // The first works the minute through, for the colony's five coins.
    let scene = Scene::new("home").home_at_work("dwarf-0");
    let world = scene.play_with(1801, &["society"]);
    let door = scene.slot("door-0");
    // Its room, worth nine, a quarter of that a day: two.
    let lease = value(&world, "Lease", door).unwrap();
    assert_eq!((lease[0], lease[2]), (scene.slot("dwarf-0"), 2));
    assert!(value(&world, "Owner", door).is_none(), "the colony's");
    // With fifty coins in the coffer, it is paid enough to buy it.
    let rich = scene.with("treasure", "Stack", "count", "Int(50)");
    let world = rich.play_with(1801, &["society"]);
    assert_eq!(
        value(&world, "Owner", door).unwrap()[0],
        rich.slot("dwarf-0")
    );
    assert!(value(&world, "Lease", door).is_none());
    let balance = value(&world, "Account", rich.slot("dwarf-0")).unwrap()[0] as i32;
    assert_eq!(balance, 50 - 9);
}

#[test]
fn a_dwarf_sleeps_in_no_bed_in_a_room_another_lives_in() {
    // The second, weary, and the only bed in the room.
    let scene = Scene::new("home").with("dwarf-1", "Rest", "amount", "Int(100)");
    let sleeps = |scene: &Scene| {
        let (_, slept) = scene.play_until(600, |world| {
            value(world, "Mind", scene.slot("dwarf-1")).unwrap()[0] == word("tasks", "sleep")
                && value(world, "Mind", scene.slot("dwarf-1")).unwrap()[1] == 1
        });
        slept
    };
    assert!(sleeps(&scene), "nobody's: it sleeps there");
    assert!(!sleeps(&scene.clone().home_of("dwarf-0")), "the first's");
    assert!(sleeps(&scene.home_of("dwarf-1")), "its own");
}

#[test]
fn a_tenant_that_cannot_pay_its_rent_is_put_out_for_one_that_can() {
    // The second rents the room, and has nothing; the first works.
    let scene = Scene::new("home")
        .home_at_work("dwarf-0")
        .home_let("dwarf-1", 2);
    let world = scene.play_with(1801, &["society"]);
    let lease = value(&world, "Lease", scene.slot("door-0")).unwrap();
    assert_eq!(lease[0], scene.slot("dwarf-0"));
    // With nobody earning to rent it after, it stands empty.
    let idle = Scene::new("home").home_let("dwarf-1", 2);
    let world = idle.play_with(1801, &["society"]);
    assert!(value(&world, "Lease", idle.slot("door-0")).is_none());
}

#[test]
fn a_bed_in_a_room_another_rents_is_its_own_too() {
    let scene = Scene::new("home")
        .with("dwarf-1", "Rest", "amount", "Int(100)")
        .home_let("dwarf-0", 2);
    let (_, slept) = scene.play_until(600, |world| {
        value(world, "Mind", scene.slot("dwarf-1")).unwrap()[0] == word("tasks", "sleep")
            && value(world, "Mind", scene.slot("dwarf-1")).unwrap()[1] == 1
    });
    assert!(!slept);
}

#[test]
fn a_dwarf_buys_the_chest_in_its_home_before_another() {
    // The first's own room with a chest in it, and one in the hall beside
    // it; a gold goblet of its own to put away.
    let chest = |id: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(10)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("timber-chest")
        )
    };
    let goblet = format!(
        r#"(id: "goblet", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-0"))}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("gold-goblet")
    );
    let scene = Scene::new("home")
        .home_of("dwarf-0")
        .work_add(&chest("home-chest", (16, 15)))
        .work_add(&chest("hall-chest", (16, 12)))
        .work_add(&goblet);
    let world = scene.play(600);
    assert_eq!(
        value(&world, "Attached", scene.slot("goblet")).unwrap()[0],
        scene.slot("home-chest")
    );
}
