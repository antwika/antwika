//! Water on the floor (D-216 to D-220): spilled out of a thing taken
//! apart, drying into the earth, mopped up and wrung out, soaking the
//! feet that step in it and tracked on, slipped on, stepped round, and
//! wiped off wet feet.

use super::*;

/// The catalogue's mop's soaking, as its kind says.
const MOP_HOLDS: u32 = 600;
/// What miners' boots soak up and how they grip.
const BOOTS_HOLD: u32 = 300;
const BOOTS_GRIP: u32 = 600;

impl Scene {
    /// The scene with a puddle, `id`, of `water` lying at `(x, y)`.
    fn spill_puddle(self, id: &str, (x, y): (i32, i32), water: u32) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Puddle": {{}}, "Water": {{"amount": Int({water}), "most": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ))
    }

    /// The scene with a dry mop, `id`, in `container`, as `craft` makes
    /// one.
    fn spill_mop(self, id: &str, container: &str) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Water": {{"amount": Int(0), "most": Int({MOP_HOLDS})}}, "Drink": {{"from": Signal(None)}}, "Pour": {{"into": Signal(None), "floor": Bool(false)}}, "Attached": {{"to": Signal(Entity("{container}")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("mop")
        ))
    }

    /// The scene with `dwarf` wearing miners' boots, `id`, holding `water`.
    fn spill_boots(self, id: &str, dwarf: &str, water: u32) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Water": {{"amount": Int({water}), "most": Int({BOOTS_HOLD})}}, "Sole": {{"grip": Int({BOOTS_GRIP})}}, "Attached": {{"to": Signal(Entity("{dwarf}")), "how": Int({WORN})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("miners-boots")
        ))
    }

    /// The scene with the dwarf `id` heading for `(dx, dy)` tiles from
    /// where it stands.
    fn spill_heading(self, id: &str, (dx, dy): (i32, i32)) -> Self {
        let line = self.line(id).to_string();
        let going = line.replacen(
            r#""Destination": {}"#,
            &format!(r#""Destination": {{"x": X({dx}), "y": Y({dy}), "set": Bool(true)}}"#),
            1,
        );
        Self(self.0.replacen(&line, &going, 1))
    }

    /// The scene with the dwarf `id` as caring as `care` (D-82).
    fn spill_care(self, id: &str, care: u32) -> Self {
        self.with(id, "Temper", "care", &format!("Int({care})"))
    }
}

/// Each puddle lying, where, and the water in it.
fn spill_puddles(world: &World) -> Vec<((i32, i32), u32)> {
    values(world, "Puddle")
        .into_iter()
        .map(|(slot, _)| {
            let tile = value(world, "Tile", slot).unwrap();
            let water = value(world, "Water", slot).unwrap()[0];
            ((tile[0].cast_signed(), tile[1].cast_signed()), water)
        })
        .collect()
}

/// The water `slot` holds.
fn spill_water(world: &World, slot: u32) -> u32 {
    value(world, "Water", slot).map_or(0, |water| water[0])
}

/// The water on the dwarf `body`'s bare feet, if any (D-218).
fn spill_film(world: &World, body: u32) -> Option<u32> {
    values(world, "Film")
        .into_iter()
        .find(|(_, film)| film[0] == body)
        .map(|(slot, _)| spill_water(world, slot))
}

/// The dwarf `slot`'s tile.
fn spill_at(world: &World, slot: u32) -> (i32, i32) {
    let walker = value(world, "Walker", slot).unwrap();
    (walker[0].cast_signed(), walker[1].cast_signed())
}

#[test]
fn a_tanner_taking_apart_a_full_waterskin_spills_its_water_where_it_works() {
    // A tanner at its tannery, set to take apart a waterskin, a full one
    // in its pack besides the empty one it drinks from, which it keeps
    // (D-227); only crafting and water run. The full skin is taken apart
    // and its 1,200 water lies where the tanner stands and, more than
    // clings to a tile, round it (D-497), less the little that dried since. Before (D-214), the skin was never taken apart;
    // taken apart without the spill, its water left the world, and the
    // tick stopped on the broken count of water.
    let scene = Scene::new("spill").spill_spare_skin();
    let number = spill_recipe(&scene.play(0), "waterskin", true);
    let scene = scene.spill_crafting("dwarf-0", number);
    let world = scene.play_with(300, &["craft", "water"]);
    assert!(
        !spill_is(&world, scene.slot("waterskin-0"), "waterskin"),
        "taken apart"
    );
    let here = spill_at(&world, scene.slot("dwarf-0"));
    let lying = spill_puddles(&world);
    let all: u32 = lying.iter().map(|&(_, water)| water).sum();
    assert!((1050..=1200).contains(&all), "{lying:?}");
    let by = |&((x, y), _): &((i32, i32), u32)| x.abs_diff(here.0) + y.abs_diff(here.1) <= 2;
    assert!(lying.iter().all(by), "{lying:?}");
}

#[test]
fn a_tanner_keeps_the_waterskin_it_drinks_from() {
    // The tanner as above, set to take apart a waterskin, its own the only
    // one: it keeps the skin it drinks from, as a miner its pick (D-227).
    // With a spare skin, the other is taken apart. Before, the only skin
    // was taken apart: in iteration 11's first run, seven of nine skins
    // went for leather scraps in the last hour, and one of the living was
    // left with a skin to drink from below.
    let scene = Scene::new("spill");
    let number = spill_recipe(&scene.play(0), "waterskin", true);
    let kept = |scene: Scene| {
        let scene = scene.spill_crafting("dwarf-0", number);
        let world = scene.play_with(300, &["craft", "water"]);
        spill_is(&world, scene.slot("waterskin-0"), "waterskin")
    };
    assert!(kept(scene.clone()), "its only skin");
    assert!(!kept(scene.spill_spare_skin()), "a spare to drink from");
}

#[test]
fn a_puddle_dries_into_the_earth_and_is_gone_once_dry() {
    // Fifty water lying, and only water running: a point dries into the
    // earth each ten ticks, as the composition says (D-217), so 20 in 200
    // ticks, the earth the richer by them besides what the dwarf sweats;
    // and in 500 the puddle is gone.
    let scene = Scene::new("wet");
    let wet = scene.clone().spill_puddle("puddle", (19, 13), 50);
    let earth = |scene: &Scene, ticks| {
        spill_water(&scene.play_with(ticks, &["water"]), scene.slot("earth"))
    };
    let world = wet.play_with(200, &["water"]);
    assert_eq!(spill_puddles(&world), vec![((19, 13), 30)]);
    assert_eq!(earth(&wet, 200) - earth(&scene, 200), 20, "into the earth");
    assert_eq!(
        spill_puddles(&wet.play_with(500, &["water"])),
        vec![],
        "dry"
    );
}

#[test]
fn a_mop_soaks_up_a_puddle_and_is_wrung_out_into_the_earth() {
    // A caring dwarf with a dry mop in its pack, three hundred water
    // lying three tiles off, on the surface: it mops the puddle up, its
    // mop taking it, and then wrings the mop out where it stands, into
    // the earth (D-219).
    let scene = Scene::new("wet")
        .spill_care("dwarf-0", 700)
        .spill_mop("mop", "backpack-0")
        .spill_puddle("puddle", (18, 13), 300);
    let mop = scene.slot("mop");
    let (mut world, schedule) = start("colony", Some(&scene.0));
    let mut most = 0;
    for _ in 0..900 {
        world = run(world, &schedule, vec![], 1);
        most = most.max(spill_water(&world, mop));
        if most >= 200 && spill_water(&world, mop) < 25 {
            break;
        }
    }
    // It took up most of the puddle; what its feet soaked up and what
    // dried, it did not.
    assert!(most >= 200, "soaked up {most}");
    assert!(
        spill_puddles(&world).iter().all(|&(at, _)| at != (18, 13)),
        "mopped"
    );
    // Wrung out but for the last of it, less than a sip, not worth
    // keeping on at.
    assert!(spill_water(&world, mop) < 25, "wrung out");
}

#[test]
fn a_caring_dwarf_mops_and_a_careless_one_leaves_the_puddle() {
    // The same dwarf and mop, as caring as 700 or 250: the caring one
    // finds the mess worth more than its digging, and mops (D-219).
    let scene = |care| {
        Scene::new("wet")
            .spill_care("dwarf-0", care)
            .spill_mop("mop", "backpack-0")
            .spill_puddle("puddle", (18, 13), 300)
    };
    let mopped = |care| {
        let scene = scene(care);
        let (world, done) =
            scene.play_until(300, |world| spill_water(world, scene.slot("mop")) > 0);
        done && spill_water(&world, scene.slot("mop")) > 0
    };
    assert!(mopped(700), "caring");
    assert!(!mopped(250), "careless");
}

#[test]
fn boots_soak_up_a_puddle_stepped_in_and_bare_feet_do_without() {
    // A dwarf walks east across three hundred water lying in its way;
    // only walking and water run (D-218). Barefoot, its feet soak some up,
    // a film on them; in boots, the boots do, and its feet stay dry.
    let scene = Scene::new("wet")
        .spill_puddle("puddle", (18, 13), 300)
        .spill_heading("dwarf-0", (7, 0));
    let dwarf = scene.slot("dwarf-0");
    let bare = scene.play_with(60, &["walk", "water"]);
    assert_eq!(spill_at(&bare, dwarf), (22, 13), "crossed");
    assert!(
        spill_film(&bare, dwarf).is_some_and(|water| water > 0),
        "wet feet"
    );
    let booted = scene.clone().spill_boots("boots", "dwarf-0", 0);
    // Slipping too, which reads the boots' grip.
    let world = booted.play_with(60, &["walk", "water", "slip"]);
    assert!(spill_water(&world, booted.slot("boots")) > 0, "wet boots");
    assert_eq!(spill_film(&world, dwarf), None, "dry feet");
}

#[test]
fn wet_boots_leave_a_wet_print_on_each_dry_tile_stepped_on() {
    // A dwarf in boots holding two hundred water walks east over dry
    // floor: each step leaves a little of it behind (D-218), and none is
    // lost, what the boots hold, the prints and what dried together.
    let scene = Scene::new("wet")
        .spill_boots("boots", "dwarf-0", 200)
        .spill_heading("dwarf-0", (7, 0));
    let world = scene.play_with(30, &["walk", "water"]);
    let prints = spill_puddles(&world);
    assert!(prints.len() >= 5, "{prints:?}");
    assert!(prints.iter().all(|&((_, y), _)| y == 13), "on its way");
    // What dried: a point from the boots and from each print every ten
    // ticks.
    let kept = spill_water(&world, scene.slot("boots"))
        + prints.iter().map(|&(_, water)| water).sum::<u32>();
    assert!((180..200).contains(&kept), "{kept}");
}

/// The notes of a slip (D-217), each the part it landed on and its harm.
fn spill_slips(world: &World) -> Vec<(u32, u32)> {
    values(world, "Note")
        .into_iter()
        .filter(|(_, note)| note[2] == 15)
        .map(|(_, note)| (note[3], note[6]))
        .collect()
}

#[test]
fn a_slip_lands_on_the_hips_a_hand_or_the_head_and_hurts_it_the_more_it_carries() {
    // A dwarf walks east across a flood that makes a slip sure; walking,
    // water, slipping and health run. It falls once on the flood, on its
    // hips, a hand or its head, three points of harm with what it
    // carries; with twenty kilograms of stone in its pack besides, seven
    // (D-217). The flood lies where it is: so much would run on over the
    // whole floor (D-497).
    let scene = Scene::new("wet")
        .spill_puddle("puddle", (18, 13), 30_000)
        .spill_heading("dwarf-0", (7, 0));
    let play = |scene: &Scene| {
        scene.play_composed(60, |text| {
            let still = text.replace("\"full\": 2000", "\"full\": 0");
            crate::only_systems(&still, &["walk", "water", "slip", "health"])
        })
    };
    let world = play(&scene);
    let slips = spill_slips(&world);
    assert_eq!(slips.len(), 1, "{slips:?}");
    let (part, harm) = slips[0];
    assert_eq!(harm, 3);
    let landed = value(&world, "Limb", part).is_some_and(|limb| limb[0] == 0 || limb[0] == 4)
        || value(&world, "Hand", part).is_some();
    assert!(landed, "on the hips, a hand or the head");
    assert!(value(&world, "Health", part).unwrap()[0] < 50, "hurt");
    let laden = scene.work_stack("stones", "stone", 10, "backpack-0");
    assert_eq!(spill_slips(&play(&laden))[0].1, 7);
}

#[test]
fn a_careful_dwarf_steps_round_a_puddle_and_a_reckless_one_crosses_it() {
    // A thirsty dwarf, its skin empty, walks to the pool at the east end
    // of the floor, three hundred water lying in its way. The careful one,
    // caring 700, steps round it; the reckless one, 250, walks through
    // (D-220).
    let crossed = |care| {
        let scene = Scene::new("wet")
            .spill_care("dwarf-0", care)
            .with("dwarf-0", "Water", "amount", "Int(1200)")
            .with("waterskin-0", "Water", "amount", "Int(0)")
            .spill_puddle("puddle", (19, 13), 300);
        let dwarf = scene.slot("dwarf-0");
        let (mut world, schedule) = start("colony", Some(&scene.0));
        let mut stepped_in = false;
        for _ in 0..300 {
            world = run(world, &schedule, vec![], 1);
            stepped_in |= spill_at(&world, dwarf) == (19, 13);
            if spill_at(&world, dwarf).0 >= 23 {
                return stepped_in;
            }
        }
        panic!("never reached the pool");
    };
    assert!(!crossed(700), "careful");
    assert!(crossed(250), "reckless");
}

#[test]
fn a_dwarf_wipes_its_wet_boots_and_the_water_is_left_on_the_floor() {
    // A caring dwarf in boots holding two hundred water wipes them dry,
    // the water onto the floor where it stands (D-218), sooner than it
    // would dig.
    let scene = Scene::new("wet")
        .spill_care("dwarf-0", 700)
        .spill_boots("boots", "dwarf-0", 200);
    let boots = scene.slot("boots");
    let (world, dry) = scene.play_until(200, |world| spill_water(world, boots) == 0);
    assert!(dry, "wiped");
    let lying: u32 = spill_puddles(&world).iter().map(|&(_, water)| water).sum();
    assert!(lying >= 180, "{lying} on the floor");
}

impl Scene {
    /// The scene with an empty waterskin besides in the tanner's pack,
    /// the one it drinks from, found before its own (D-227).
    fn spill_spare_skin(self) -> Self {
        self.work_add(&format!(
            r#"(id: "spare-skin", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Water": {{"amount": Int(0), "most": Int(1200)}}, "Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("waterskin")
        ))
    }

    /// The scene with the dwarf `id` set to work the recipe numbered
    /// `number`, as if it had chosen to.
    fn spill_crafting(self, id: &str, number: u32) -> Self {
        let line = self.line(id).to_string();
        let set = line.replacen(
            r#""Mind": {"#,
            &format!(
                r#""Mind": {{"task": Int({}), "working": Bool(true), "make": Int({number}), "#,
                word("tasks", "craft")
            ),
            1,
        );
        Self(self.0.replacen(&line, &set, 1))
    }
}

/// The number of the recipe that makes `kind`, or, `apart`, takes it
/// apart.
fn spill_recipe(world: &World, kind: &str, apart: bool) -> u32 {
    let kind = kind_number(kind);
    values(world, "Recipe")
        .into_iter()
        .find(|(_, recipe)| {
            recipe[19] == u32::from(apart) && recipe[if apart { 2 } else { 8 }] == kind
        })
        .map(|(_, recipe)| recipe[0])
        .unwrap()
}

/// Whether the thing in `slot` is of `kind`: a slot freed is taken by
/// the next thing spawned.
fn spill_is(world: &World, slot: u32, kind: &str) -> bool {
    value(world, "Stack", slot).is_some_and(|stack| stack[0] == kind_number(kind))
}

/// The first thing of `kind`.
fn spill_thing(world: &World, kind: &str) -> Option<u32> {
    values(world, "Stack")
        .into_iter()
        .find(|(_, stack)| stack[0] == kind_number(kind))
        .map(|(slot, _)| slot)
}

#[test]
fn boots_and_a_mop_are_made_dry_with_room_to_soak_up_water() {
    // A tanner set to make miners' boots, the makings in its pack, only
    // crafting running: the boots are made dry, with room for 300 water,
    // and a sole that grips 600 better than bare feet (D-218). At a
    // tailor's table instead, a mop: room for 600, and asked to drink from
    // nothing and pour nowhere yet (D-219).
    let scene = Scene::new("spill");
    let world = scene.play(0);
    let boots = scene
        .clone()
        .spill_crafting("dwarf-0", spill_recipe(&world, "miners-boots", false))
        .work_stack("leather", "leather", 2, "backpack-0")
        .work_stack("thread", "moss-thread", 2, "backpack-0")
        .work_stack("nails", "iron-nails", 6, "backpack-0");
    let made = boots.play_with(300, &["craft"]);
    let pair = spill_thing(&made, "miners-boots").expect("made");
    assert_eq!(value(&made, "Water", pair), Some(vec![0, BOOTS_HOLD]));
    assert_eq!(value(&made, "Sole", pair), Some(vec![BOOTS_GRIP]));
    let mop = scene
        .with("workshop-23", "Workshop", "number", "Int(16)")
        .spill_crafting("dwarf-0", spill_recipe(&world, "mop", false))
        .work_stack("cloth", "cloth", 1, "backpack-0")
        .work_stack("handle", "tool-handle", 1, "backpack-0");
    let made = mop.play_with(300, &["craft"]);
    let mop = spill_thing(&made, "mop").expect("made");
    assert_eq!(value(&made, "Water", mop), Some(vec![0, MOP_HOLDS]));
    assert_eq!(
        value(&made, "Drink", mop).map(|drink| drink[0]),
        Some(u32::MAX)
    );
    assert_eq!(value(&made, "Pour", mop), Some(vec![u32::MAX, 0, 0]));
}

#[test]
fn a_tailor_taking_apart_a_wet_mop_spills_what_it_soaked_up() {
    // At a tailor's table, a tailor set to take apart a mop holding three
    // hundred water, only crafting and water running: a mop asks to drink
    // and to pour, as `craft` makes one, and asked to do neither, its
    // water is still, and spills where the tailor works (D-216).
    let scene = Scene::new("spill")
        .with("workshop-23", "Workshop", "number", "Int(16)")
        .spill_mop("mop", "backpack-0");
    let number = spill_recipe(&scene.play(0), "mop", true);
    let scene = scene
        .spill_crafting("dwarf-0", number)
        .with("mop", "Water", "amount", "Int(300)");
    let world = scene.play_with(300, &["craft", "water"]);
    assert_eq!(spill_thing(&world, "mop"), None, "taken apart");
    let lying: u32 = spill_puddles(&world).iter().map(|&(_, water)| water).sum();
    assert!((270..=300).contains(&lying), "{lying}");
}
