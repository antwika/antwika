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
    pub(super) fn home_let(self, tenant: &str, rent: u32) -> Self {
        let line = self.line("door-0").to_string();
        let changed = line.replacen(
            r#""Door": {}"#,
            &format!(r#""Door": {{}}, "Lease": {{"tenant": Signal(Entity("{tenant}")), "rent": Int({rent})}}"#),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with the room's door owned by `owner`.
    pub(super) fn home_of(self, owner: &str) -> Self {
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
    // It rents the room, worth nine, at the rent the colony voted at the
    // start, before any room was known: the homeless, with no room to
    // price, would have it nothing (D-310).
    let lease = value(&world, "Lease", door).unwrap();
    assert_eq!((lease[0], lease[2]), (scene.slot("dwarf-0"), 0));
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
fn a_tenant_of_the_colonys_pays_what_the_colony_asks_now_not_what_it_was_let_at() {
    // The second rents the colony's room, let at two, and has nothing.
    // The colony asks its rent each payday (D-169, D-313): voted at the
    // start, with no room known, nothing; so the second pays nothing and
    // stays. Before, it owed the two it was let at, was put out, and the
    // first, who works, took the room. A landlord's tenant that cannot
    // pay is put out still (`society::housing`'s tests).
    let scene = Scene::new("home")
        .home_at_work("dwarf-0")
        .home_let("dwarf-1", 2);
    let world = scene.play_with(1801, &["society"]);
    let lease = value(&world, "Lease", scene.slot("door-0")).unwrap();
    assert_eq!((lease[0], lease[2]), (scene.slot("dwarf-1"), 0));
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

#[test]
fn the_homeless_would_have_the_rent_what_their_wage_pays_of_the_cheapest_empty_room() {
    // The room, worth nine, known from the start, and both dwarves, with
    // no home, paid two at the last payday: each would have the rent two
    // ninths of a room's worth, what two pays of it (D-310).
    let paid = |scene: Scene, dwarf: &str| {
        let line = scene.line(dwarf).to_string();
        let changed = line.replacen(r#""Account": {"#, r#""Account": {"earned": Int(2), "#, 1);
        Scene(scene.0.replacen(&line, &changed, 1))
    };
    let scene = paid(paid(Scene::new("home"), "dwarf-0"), "dwarf-1").work_add(
        r#"(id: "room-0", components: {"Room": {"door": Signal(Entity("door-0")), "z": Int(0), "x0": Int(16), "y0": Int(14), "x1": Int(18), "y1": Int(16), "tiles": Int(9), "worth": Int(9)}}),"#,
    );
    let world = scene.play_with(1, &["society"]);
    assert_eq!(values(&world, "Polity")[0].1[2], 222);
}

#[test]
fn a_landlords_tenant_that_cannot_pay_its_rent_is_put_out() {
    // The first owns the room and lives in its own, known from the start;
    // it has let it to the second at two a payday, and the second has
    // nothing: at the payday it is put out (D-169), a landlord's lease
    // standing as agreed (D-313). At the vote the first, in its own and
    // letting nothing yet, would have the rent as the tax (D-311).
    let scene = Scene::new("home")
        .home_of("dwarf-0")
        .home_let("dwarf-1", 2)
        .work_add(
            r#"(id: "room-0", components: {"Room": {"door": Signal(Entity("door-0")), "z": Int(0), "x0": Int(16), "y0": Int(14), "x1": Int(18), "y1": Int(16), "tiles": Int(9), "worth": Int(9)}}),"#,
        );
    let world = scene.play_with(1801, &["society"]);
    assert!(value(&world, "Lease", scene.slot("door-0")).is_none());
}
