//! How the colony governs itself (D-165): its rates, the middle of what
//! its grown dwarves would have, and its offices, to the dwarf most
//! of them feel warmest to; a new treasurer has the coffer's lock
//! changed, and the old key handed in and cut for it (D-194).

use super::*;

/// The colony's government in `world`, by the names of its fields.
fn polity(world: &World, field: &str) -> u32 {
    let at = ["tax", "reserve", "rent", "fine", "treasurer"]
        .iter()
        .position(|name| *name == field)
        .unwrap();
    // The treasurer is an entity: its slot, after the four rates.
    values(world, "Polity")[0].1[at]
}

impl Scene {
    /// The scene with `field` of `dwarf`'s account at `value`.
    fn polity_account(self, dwarf: &str, field: &str, value: u32) -> Self {
        let line = self.line(dwarf).to_string();
        let changed = line.replacen(
            r#""Account": {"#,
            &format!(r#""Account": {{"{field}": Int({value}), "#),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }
}

#[test]
fn the_colony_taxes_as_much_as_the_middle_of_its_dwarves_would_have_it() {
    // A dwarf that lived on its wages would have half of what one dwarf
    // pays another taxed; one that lived on what it sold, none.
    let scene = Scene::new("treasury").polity_account("dwarf-0", "wages", 100);
    let taxed = |scene: &Scene| polity(&scene.play_with(1, &["society"]), "tax");
    let trader = scene.clone().polity_account("dwarf-1", "takings", 100);
    assert_eq!(taxed(&trader), 0, "the lower of the two");
    let earner = scene.polity_account("dwarf-1", "wages", 40);
    assert_eq!(taxed(&earner), 500);
    // Of neither, a dwarf would have it halfway: a quarter.
    assert_eq!(taxed(&Scene::new("treasury")), 250);
}

#[test]
fn each_dwarf_would_have_the_treasury_keep_as_much_as_it_is_thrifty() {
    // The colony's own: its dwarves' thrift within their bounds, and as
    // much what each has put by (D-567), here nothing.
    let scene = Scene::new("treasury");
    let kept = |thrift: [u32; 2]| {
        let scene = scene
            .clone()
            .with(
                "dwarf-0",
                "Temper",
                "thrift",
                &format!("Int({})", thrift[0]),
            )
            .with(
                "dwarf-1",
                "Temper",
                "thrift",
                &format!("Int({})", thrift[1]),
            );
        polity(&scene.play_with(1, &["society"]), "reserve")
    };
    // Its dwarves are thrifty from 6 to 12: the least would have none
    // kept, the most half as it has nothing put by, and one between, a
    // quarter; and of that never more than half.
    assert_eq!(kept([6, 12]), 0, "the lower of the two");
    assert_eq!(kept([9, 12]), 125);
    assert_eq!(kept([12, 12]), 250);
    // Both with much put by, as much as is ever kept; one of them waiting
    // for its pay, nothing.
    let rich = |arrears: u32| {
        let scene = ["dwarf-0", "dwarf-1"]
            .into_iter()
            .fold(scene.clone(), |scene, dwarf| {
                scene.with(dwarf, "Temper", "thrift", "Int(12)").with(
                    dwarf,
                    "Account",
                    "balance",
                    &format!(r#"Int(30), "arrears": Int({arrears})"#),
                )
            });
        polity(&scene.play_with(1, &["society"]), "reserve")
    };
    assert_eq!((rich(0), rich(2)), (500, 0));
}

#[test]
fn the_dwarf_most_think_best_of_is_chosen_treasurer_and_cut_a_key() {
    // The first thinks well of the second; the second of nobody.
    let scene = Scene::new("treasury").minds_regard("dwarf-0", "dwarf-1", 300);
    let world = scene.play_with(3, &["society"]);
    assert_eq!(polity(&world, "treasurer"), scene.slot("dwarf-1"));
    // The judge, of the others: the first.
    assert_eq!(values(&world, "Polity")[0].1[6], scene.slot("dwarf-0"));
    // A key cut for the coffer, in the new treasurer's pack, opens it;
    // the old one, handed in, is gone, not left in the old treasurer's
    // pack to open nothing (D-194): the only key there is.
    let lock = value(&world, "Lock", scene.slot("coffer")).unwrap()[0];
    assert_eq!(
        value(&world, "Attached", lock).unwrap()[0],
        scene.slot("backpack-1")
    );
    let keys: Vec<u32> = values(&world, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == kind_number("key"))
        .map(|(slot, _)| slot)
        .collect();
    assert_eq!(keys, vec![lock]);
    // Were the second a goat, however well thought of, it would be neither (D-719).
    let text = scene.0.clone();
    let at = text.find(r#"(id: "dwarf-1""#).unwrap();
    let wild = text[at..].replacen(
        "components: {",
        r#"components: {"Species": {"number": Int(1)}, "#,
        1,
    );
    let goat = Scene(format!("{}{wild}", &text[..at]));
    let world = goat.play_with(3, &["society"]);
    assert_eq!(polity(&world, "treasurer"), goat.slot("dwarf-0"));
    assert_ne!(values(&world, "Polity")[0].1[6], goat.slot("dwarf-1"));
    // Thinking nothing of each other, the founders' treasurer stays.
    let world = Scene::new("treasury").play_with(3, &["society"]);
    assert_eq!(polity(&world, "treasurer"), scene.slot("dwarf-0"));
}

#[test]
fn the_rent_is_voted_by_those_it_touches_and_the_homeless_would_have_it_cheap() {
    // Two dwarves with no home, who neither let nor rent, and no room
    // empty to rent: each, as one who would rent, would have the rent what
    // its wage pays of one, and of none, nothing (D-310). Before, each
    // said half, a quarter of a room's worth each payday, and with that
    // nobody could rent, nor bring the rent down by renting.
    let rent = |scene: &Scene| polity(&scene.play_with(1, &["society"]), "rent");
    assert_eq!(rent(&Scene::new("treasury")), 0, "the homeless");
    // Landlords living on what they let would have half of it.
    let landlords = Scene::new("treasury")
        .polity_account("dwarf-0", "lets", 100)
        .polity_account("dwarf-1", "lets", 100);
    assert_eq!(rent(&landlords), 500);
}
