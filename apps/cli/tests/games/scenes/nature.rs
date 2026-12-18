//! What makes each dwarf itself (D-162): a knack and a fumble, food it
//! relishes and loathes, a pastime it loves best.

use super::*;

impl Scene {
    /// The scene with `dwarf` of a nature: plain, but for `traits`, each
    /// a Nature field and its value.
    fn nature_of(self, dwarf: &str, traits: &[(&str, u32)]) -> Self {
        let none = u32::MAX;
        let mut nature = [
            ("knack", none),
            ("fumble", none),
            ("fare", none),
            ("loathes", none),
            ("pastime", none),
            ("strength", 100),
        ];
        for &(field, value) in traits {
            nature.iter_mut().find(|(at, _)| *at == field).unwrap().1 = value;
        }
        let fields: Vec<String> = nature
            .iter()
            .map(|(field, value)| format!(r#""{field}": Int({value})"#))
            .collect();
        let line = self.line(dwarf).to_string();
        let natured = line.replacen(
            r#""Mood": {"#,
            &format!(r#""Nature": {{{}}}, "Mood": {{"#, fields.join(", ")),
            1,
        );
        Self(self.0.replacen(&line, &natured, 1))
    }
}

/// The role numbered as the minds' vocabulary lists it.
fn role(name: &str) -> u32 {
    word("roles", name)
}

#[test]
fn a_miner_digs_half_again_as_fast_at_its_knack_and_slower_at_its_fumble() {
    // A dwarf nine ticks into digging a tile of ore, with a plain pick.
    let scene = Scene::new("work-ore");
    let dug = |scene: &Scene| value(&scene.play(10), "Toil", scene.slot("dwarf-0")).unwrap()[0];
    // A: plain: a hundred hundredths a tick.
    assert_eq!(dug(&scene), 900);
    // B: born to mine: 150.
    let knack = scene
        .clone()
        .nature_of("dwarf-0", &[("knack", role("miner"))]);
    assert_eq!(dug(&knack), 1350);
    // C: fumbling it: 70.
    let fumble = scene
        .clone()
        .nature_of("dwarf-0", &[("fumble", role("miner"))]);
    assert_eq!(dug(&fumble), 630);
}

/// A dwarf by the hearth, nowhere else to eat, with `energy` of its
/// 3000 and `food` in the hearth's store, each a kind of the
/// catalogue's holding 1200.
fn hungry(energy: u32, food: &[&str]) -> Scene {
    food.iter().fold(
        Scene::new("work-hearth").with("dwarf-0", "Energy", "amount", &format!("Int({energy})")),
        |scene, kind| scene.work_food(kind, kind, 1200, "workshop-3"),
    )
}

/// What `scene` leaves of the `kinds` once its dwarf has eaten.
fn left(scene: &Scene, kinds: [&str; 2]) -> [bool; 2] {
    let world = scene.play(300);
    kinds.map(|kind| {
        values(&world, "Stack")
            .iter()
            .any(|(_, stack)| stack[0] == kind_number(kind))
    })
}

#[test]
fn a_hungry_dwarf_eats_the_food_it_relishes_and_leaves_the_food_it_loathes() {
    // Hungry for one of the two.
    let scene = hungry(1500, &["roast", "meal"]);
    let eats = |traits: &[(&str, u32)]| {
        left(
            &scene.clone().nature_of("dwarf-0", traits),
            ["roast", "meal"],
        )
    };
    // A: plain: the one it comes to first.
    let plain = eats(&[]);
    assert_eq!(plain, [true, false]);
    // B: relishing the other: that.
    assert_eq!(eats(&[("fare", kind_number("roast"))]), [false, true]);
    // C: loathing the one it would eat: the other.
    assert_eq!(eats(&[("loathes", kind_number("meal"))]), [false, true]);
}

#[test]
fn food_a_dwarf_relishes_cheers_it_and_food_it_loathes_sours_it() {
    // A hungry dwarf, a roast the only food: thirty ticks on, it has
    // put it in its mouth.
    let scene = hungry(600, &["roast"]);
    let roast = kind_number("roast");
    let mood = |traits: &[(&str, u32)]| {
        let scene = scene.clone().nature_of("dwarf-0", traits);
        value(&scene.play(30), "Mood", scene.slot("dwarf-0")).unwrap()[0] as i32
    };
    // A: plain: what a roast cheers, less what the hunger before it cost.
    assert_eq!(mood(&[]), 32);
    // B: relished: 150 more, less the more it drifts back for being
    // higher, by its share of a point (D-438).
    assert_eq!(mood(&[("fare", roast)]), 177);
    // C: loathed: eaten all the same, with nothing else to eat, and 150
    // less, the mood drifting the less back for being lower.
    assert_eq!(mood(&[("loathes", roast)]), -112);
}

#[test]
fn a_dwarf_unwinds_twice_as_fast_with_the_pastime_it_loves_best() {
    // A worn-down dwarf with a puzzle box in its pack, to play alone.
    let scene = Scene::new("decor")
        .with("dwarf-0", "Leisure", "amount", "Int(0)")
        .work_stack("pastime", "puzzle-box", 1, "backpack-0");
    let unwound =
        |scene: &Scene| value(&scene.play(200), "Leisure", scene.slot("dwarf-0")).unwrap()[0];
    let plain = unwound(&scene);
    let loved = scene.nature_of("dwarf-0", &[("pastime", kind_number("puzzle-box"))]);
    // Its joy is five a tick, ten for the pastime it loves best.
    assert_eq!((plain, unwound(&loved)), (990, 1980));
}
