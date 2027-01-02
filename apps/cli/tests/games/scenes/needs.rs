//! What dwarves do for their needs: drink, eat, buy, sleep (D-81).

use super::*;

impl Scene {
    /// The scene with a wound of `kind` on the part `id`, so many ticks from
    /// healed, seen to or not.
    fn with_wound(self, id: &str, kind: u32, left: u32, tended: u32) -> Self {
        let line = self.line(id).to_string();
        let wound = format!(
            r#""Wound": {{"kind": Int({kind}), "left": Int({left}), "tended": Bool({}), "known": Bool({})}}, "Harm": {{}}"#,
            tended > 0,
            tended > 0
        );
        let cut = line.replacen(r#""Harm": {}"#, &wound, 1);
        Self(self.0.replacen(&line, &cut, 1))
    }
}

impl Scene {
    /// The scene without the hand `id`: what it held lies loose.
    fn needs_without_hand(self, id: &str) -> Self {
        let held = format!(r#""to": Signal(Entity("{id}")), "how": Int({HELD})"#);
        let seen =
            format!(r#""by": Signal(Entity("{id}")), "x": X(0), "y": Y(0), "how": Int({HELD})"#);
        let loose = self
            .0
            .replace(
                &held,
                &format!(r#""to": Signal(None), "how": Int({LOOSE})"#),
            )
            .replace(
                &seen,
                &format!(r#""by": Signal(None), "x": X(0), "y": Y(0), "how": Int({LOOSE})"#),
            );
        Self(loose).without(id)
    }

    /// The scene without the dwarf numbered `n`: its body, what it knows
    /// and what it has.
    fn needs_without_dwarf(self, n: u32) -> Self {
        let ids =
            ["dwarf", "pick", "coin", "backpack", "waterskin"].map(|what| format!("{what}-{n}"));
        let gone = |line: &str| {
            let line = line.trim_start();
            ids.iter().any(|id| {
                line.starts_with(&format!("(id: \"{id}\""))
                    || line.starts_with(&format!("(id: \"{id}-"))
            })
        };
        Self(
            self.0
                .lines()
                .filter(|line| !gone(line))
                .map(|line| format!("{line}\n"))
                .collect(),
        )
    }

    /// The scene with dwarf 0's fat used up (D-91).
    fn needs_lean(self) -> Self {
        ["dwarf-0-belly-fat", "dwarf-0-fat-0", "dwarf-0-fat-1"]
            .iter()
            .fold(self, |scene, fat| {
                scene.with(fat, "Energy", "amount", "Int(0)")
            })
    }
}

/// How many things of the kind numbered `kind` are inside `slot`: a coin
/// 0, a meal 4.
fn needs_inside(world: &World, kind: u32, slot: u32) -> u32 {
    values(world, "Stack")
        .into_iter()
        .filter(|(at, stack)| {
            stack[0] == kind
                && value(world, "Attached", *at).is_some_and(|link| link[0] == slot && link[2] == 3)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}

#[test]
fn a_hungry_dwarf_buys_a_meal_with_the_price_in_its_purse_else_eats_a_mushroom() {
    // A thrifty-free dwarf beside the stall, a mushroom three tiles off.
    let scene = Scene::new("meal");
    let mushroom = scene.slot("mushroom-0");
    let ate = |scene: &Scene| {
        let world = scene.play(600);
        // The mushroom, if its slot still holds one: once it is eaten, a
        // stone the dwarf digs may take its slot (D-193).
        (
            till(&world, scene),
            value(&world, "Stack", mushroom)
                .is_some_and(|stack| stack[0] == kind_number("mushroom")),
        )
    };
    let price = |coins: u32| {
        scene
            .clone()
            .with("coin-0", "Stack", "count", &format!("Int({coins})"))
    };
    // A: the price, 3 coins: it pays them and leaves the mushroom.
    assert_eq!(ate(&price(3)), (3, true));
    // B: a coin short: it eats the mushroom and pays nothing.
    assert_eq!(ate(&price(2)), (0, false));
}

#[test]
fn a_buyer_pays_what_the_larder_asks_from_its_pack_and_the_trader_hands_a_meal_over() {
    // The same dwarf with ten coins.
    let scene = Scene::new("meal");
    let bought = |scene: &Scene| {
        let world = scene.play(100);
        // It keeps its coins in its pack, having no purse (D-174).
        let (purse, larder) = (scene.slot("backpack-0"), scene.slot("larder"));
        (
            needs_inside(&world, 0, purse),
            till(&world, scene),
            needs_inside(&world, 4, larder),
        )
    };
    // A: a full larder, a meal at 3: 3 of its 10 coins into the till, and
    // a meal of the 6 handed over.
    assert_eq!(bought(&scene), (7, 3, 5));
    // B: a meal short, at 5: 5 coins, and a meal of the 5.
    let short = scene
        .without("meal-5")
        .with("market", "Market", "price", "Int(5)");
    assert_eq!(bought(&short), (5, 5, 4));
}

#[test]
fn a_meal_costs_two_coins_more_for_each_the_larder_is_short() {
    // The stall, and nobody to buy.
    let scene = Scene::new("needs-stall");
    let price = |scene: &Scene| value(&scene.play(1), "Market", scene.slot("market")).unwrap()[0];
    // A: six meals in the larder, full: 3 coins.
    assert_eq!(price(&scene), 3);
    // B: five: 5 coins.
    assert_eq!(price(&scene.without("meal-5")), 5);
}

#[test]
fn the_trader_brings_no_meal_from_nowhere_into_a_larder_short_of_full() {
    // The stall, and nobody to buy, a meal short: none is brought, the
    // colony selling only what its dwarves make (D-339); the price is
    // the larder's, of five.
    let scene = Scene::new("needs-stall").without("meal-5");
    let larder = scene.slot("larder");
    let world = scene.play(600);
    let price = value(&world, "Market", scene.slot("market")).unwrap()[0];
    assert_eq!((needs_inside(&world, 4, larder), price), (5, 5));
}

#[test]
fn a_dwarf_with_one_hand_left_pays_with_it_and_a_handless_one_takes_nothing() {
    // A hungry dwarf four tiles from the stall, no mushroom about, one of
    // its hands lost: either is as able as the other (D-174).
    let scene = Scene::new("needs-one-hand").needs_without_hand("dwarf-0-hand-0");
    // The till, and the dwarf's task.
    let bought = |scene: &Scene| {
        let world = scene.play(60);
        (
            till(&world, scene),
            value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[0],
        )
    };
    // A: a hand left: it pays from its pack and eats.
    assert_eq!(bought(&scene), (3, 2));
    // B: no hand: it goes hungry.
    assert_eq!(bought(&scene.needs_without_hand("dwarf-0-hand-1")), (0, 0));
}

#[test]
fn the_most_pressing_need_comes_first_and_the_next_after_it() {
    // A dwarf nearly dry and nearly spent with tiredness, its waterskin
    // empty, between the pool and a bed.
    // The pool a well's, clean (D-322).
    let scene = Scene::new("needs-pressing").clean_pools();
    let dwarf = scene.slot("dwarf-0");
    let task = |world: &World| value(world, "Mind", dwarf).unwrap()[0];
    // What it does at once and why, as its sheet shows it (D-117): the
    // habit its hand follows, the rule it chose and the one weighed next.
    let first = |scene: &Scene| {
        let world = scene.play(2);
        let thought = value(&world, "Thought", dwarf).unwrap();
        (task(&world), thought[0], thought[1], thought[3])
    };
    // What it does next, and whether it has more water than `water`.
    let next = |scene: &Scene, water: u32| {
        let world = scene.play(150);
        (
            task(&world),
            value(&world, "Water", dwarf).unwrap()[0] > water,
        )
    };
    // A: thirst weighs more: on its way, its hand rests, the rule to drink
    // over the rule to sleep; it drinks its fill (D-482), then goes to
    // bed.
    assert_eq!(first(&scene), (1, u32::MAX, 1, 4));
    assert_eq!(next(&scene, 600), (3, true));
    // B: less thirsty: to bed at once, the rule to drink weighed next.
    let less = scene
        .clone()
        .with("dwarf-0", "Water", "amount", "Int(1400)");
    assert_eq!(first(&less), (3, u32::MAX, 4, 1));
    assert_eq!(next(&less, 1400), (3, false));
}

#[test]
fn a_tired_dwarf_goes_to_bed_unless_it_is_keen_enough_to_work_on() {
    // A dwarf two thirds tired, by a bed.
    let scene = Scene::new("needs-bed");
    let task = |scene: &Scene| value(&scene.play(10), "Mind", scene.slot("dwarf-0")).unwrap()[0];
    // A: an even worker: to bed.
    assert_eq!(task(&scene), 3);
    // B: twice as keen: it mines on.
    assert_eq!(
        task(&scene.with("dwarf-0", "Temper", "work", "Int(300)")),
        0
    );
}

#[test]
fn a_dwarf_digs_the_rock_it_began_on_out_before_it_goes_to_bed() {
    // D-482. A dwarf at a rock, by a bed, that grows more tired than it is
    // keen to dig on as it digs, though in no hardship: it goes to bed once
    // its rock is dug out. Before, it left it half dug.
    let scene = Scene::new("needs-bed").with("dwarf-0", "Rest", "amount", "Int(1212)");
    let dwarf = scene.slot("dwarf-0");
    // The ticks it has dug at its rock, and the rocks dug out.
    let digging = std::cell::Cell::new((0, 0));
    let left = std::cell::Cell::new(0);
    let (_, slept) = scene.play_until(600, |world| {
        let mines = value(world, "Mind", dwarf).unwrap()[0] == word("tasks", "mine");
        let toil = value(world, "Toil", dwarf).unwrap();
        let (dug, done) = digging.get();
        if !mines && dug > 2 && toil[5] == done {
            left.set(left.get() + 1);
        }
        let at_it = mines && toil[7] > 0;
        let same = at_it && toil[5] == done;
        digging.set((if same { dug + 1 } else { 0 }, toil[5]));
        value(world, "Mind", dwarf).unwrap()[0] == word("tasks", "sleep")
    });
    assert!(slept, "it goes to bed");
    assert_eq!(left.get(), 0, "rocks left half dug");
}

#[test]
fn two_tired_dwarves_by_one_bed_do_not_both_lie_down_in_it() {
    // Two dwarves two thirds tired, a bed between them, each a step from
    // it (D-467): both choose it on the same tick, one has it (D-482), and
    // the other does not lie down in it too. In the colony two
    // were found in one bed; this scene holds what is wanted, it did not
    // show the fault: here the second thinks again before it arrives.
    let scene = Scene::new("needs-bed-two");
    let world = scene.play(40);
    let lies = |name: &str| {
        let slot = scene.slot(name);
        let asleep = value(&world, "Rest", slot).unwrap()[2] == 1;
        let walker = value(&world, "Walker", slot).unwrap();
        (asleep, (walker[0], walker[1]))
    };
    let ((first, bed), (second, at)) = (lies("dwarf-0"), lies("dwarf-1"));
    assert!(first || second, "one asleep in the bed");
    assert!(!(first && second && at == bed), "the other not in it too");
}

#[test]
fn a_dwarf_too_full_to_swallow_what_is_in_its_mouth_is_not_held_eating() {
    // As above, the dwarf two thirds tired by a bed, with a mushroom in
    // its mouth. Its stomach full, the mushroom stays in its mouth until
    // it has digested some, and eating no longer holds it (D-208): to
    // bed. With room in its stomach, it eats first. Before, eating held
    // it whatever its stomach: in iteration 8's run a miner stood at 2%
    // rest for twenty minutes, a mushroom in its mouth and fed 99%, its
    // choice of bed never carried out, its mood at −403.
    let scene = Scene::new("needs-bed").work_add(&format!(
        r#"(id: "chewed", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(800), "most": Int(800)}}, "Attached": {{"to": Signal(Entity("dwarf-0-mouth")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("mushroom")
    ));
    let task = |scene: &Scene| value(&scene.play(10), "Mind", scene.slot("dwarf-0")).unwrap()[0];
    let full = scene
        .clone()
        .with("dwarf-0-stomach", "Energy", "amount", "Int(3000)");
    assert_eq!(task(&full), 3, "to bed");
    assert_eq!(task(&scene), 0, "eating first");
}

#[test]
fn a_dwarf_low_on_water_sips_from_its_waterskin() {
    // A dwarf below three quarters of its water, with a full waterskin and
    // no pool.
    let scene = Scene::new("needs-sip");
    let skin =
        |scene: &Scene| value(&scene.play(10), "Water", scene.slot("waterskin-0")).unwrap()[0];
    // A: it sips.
    assert!(skin(&scene) < 1200);
    // B: full of water: the skin stays full.
    assert_eq!(
        skin(&scene.with("dwarf-0", "Water", "amount", "Int(2400)")),
        1200
    );
}

#[test]
fn a_dwarf_drinking_at_the_pool_fills_its_waterskin() {
    // A thirsty dwarf by the pool, its waterskin half full.
    // The pool a well's, clean (D-322).
    let scene = Scene::new("needs-fill").clean_pools();
    let skin =
        |scene: &Scene| value(&scene.play(30), "Water", scene.slot("waterskin-0")).unwrap()[0];
    // A: it drinks, and the skin fills.
    assert_eq!(skin(&scene), 1200);
    // B: not thirsty: it does not drink, and the skin stays half full.
    assert_eq!(
        skin(&scene.with("dwarf-0", "Water", "amount", "Int(2400)")),
        600
    );
}

#[test]
fn a_dwarf_with_no_energy_left_lies_where_it_fell_until_another_feeds_it() {
    // A dwarf with no energy and no fat left, a ripe mushroom by it, and
    // another dwarf a few tiles off.
    let scene = Scene::new("needs-fallen").needs_lean();
    // Whether it works, whether it has eaten, whether the mushroom is
    // left, and how warmly it thinks of another at most.
    let fed = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-0");
        let world = scene.play(120);
        let warmest = values(&world, "Regard")
            .into_iter()
            .filter(|(_, regard)| regard[0] == dwarf)
            .map(|(_, regard)| regard[4].cast_signed())
            .max();
        (
            value(&world, "Mind", dwarf).unwrap()[1],
            value(&world, "Energy", dwarf).unwrap()[0] > 300,
            // Scraps may lie where it was (D-512).
            value(&world, "Stack", scene.slot("mushroom-0"))
                .is_some_and(|stack| stack[0] == kind_number("mushroom")),
            warmest,
        )
    };
    // A: alone: it neither works nor eats, the mushroom by it.
    assert_eq!(
        fed(&scene.clone().needs_without_dwarf(1)),
        (0, false, true, None)
    );
    // B: the other puts the mushroom in its mouth: it eats it up, gets up
    // and works, and thinks warmly of the dwarf that fed it.
    // Warmer still for a word since (D-513).
    let (works, eaten, left, warmest) = fed(&scene);
    assert_eq!((works, eaten, left), (1, true, false));
    assert!(warmest >= Some(400), "{warmest:?}");
}

#[test]
fn a_hungry_dwarf_eats_a_roast_from_the_hearths_store_and_keeps_its_coins() {
    // A hungry dwarf between the stall and the hearth.
    let scene = Scene::new("needs-hearth");
    let ate = |scene: &Scene| {
        let world = scene.play(300);
        (
            values(&world, "Stack")
                .iter()
                .any(|(_, stack)| stack[0] == kind_number("roast")),
            till(&world, scene),
        )
    };
    // A: a roast in the hearth's store: it eats that, charged to its
    // account, not paid at the stall (D-318).
    let roast = scene
        .clone()
        .work_food("roast", "roast", 1200, "workshop-3");
    assert_eq!(ate(&roast), (false, 0));
    // B: none: it buys a meal at the stall.
    assert_eq!(ate(&scene), (false, 3));
    // C: the roast, but no coins to pay for it: it leaves it.
    // There is money in the world still (D-521), in the hearth's store.
    let penniless = roast
        .without("coin-0")
        .work_stack("lost", "coin", 1, "workshop-3");
    assert!(ate(&penniless).0, "left");
    // D: no coins in hand, but its account in credit, wages the
    // treasurer has not brought it: the account pays (D-392).
    let line = penniless.line("dwarf-0").to_string();
    let credited = line.replacen(
        r#""Account": {"balance": Int(0)}"#,
        r#""Account": {"balance": Int(5)}"#,
        1,
    );
    assert_ne!(credited, line, "the account set");
    let credited = Scene(penniless.0.replacen(&line, &credited, 1));
    assert!(!ate(&credited).0, "eaten on its account");
}

#[test]
fn a_hungry_dwarf_eats_what_lies_on_a_stockpile_and_is_charged_for_it() {
    // D-493: as above, the roast on a stockpile's tile, not in a store: it
    // is eaten there all the same, at the colony's price.
    let scene = Scene::new("needs-hearth")
        .work_add(&format!(
            r#"(id: "roast", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(1200), "most": Int(1200)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("roast")
        ))
        .work_add(r#"(id: "pile", at: (17, 12), components: {"Mark": {"kind": Int(3), "what": Int(3)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#);
    let world = scene.play(300);
    let left = values(&world, "Stack")
        .iter()
        .any(|(_, stack)| stack[0] == kind_number("roast"));
    assert_eq!(
        (left, till(&world, &scene)),
        (false, 0),
        "eaten, unpaid at the stall"
    );
    let account = value(&world, "Account", scene.slot("dwarf-0")).unwrap();
    assert!((account[0] as i32) < 0, "charged: {}", account[0] as i32);
}

#[test]
fn food_taken_from_a_store_to_eat_is_charged_to_the_eater_or_a_childs_parent() {
    // The mason's hand took a roast out of the carpenter's bench's store
    // to eat it: the colony charges it what it asks, the roast's worth, the
    // store holding no more of it, to its account; a child, the smith its
    // parent, to the smith's (D-318).
    let scene = Scene::new("carry-pair").work_food("roast", "roast", 1200, "workshop-12");
    let line = scene.line("dwarf-0-hand-1").to_string();
    let taken = line.replacen(
        r#""Deed": {"item": Signal(None), "into": Signal(None)}"#,
        r#""Deed": {"act": Int(1), "item": Signal(Entity("roast")), "into": Signal(Entity("workshop-12")), "done": Bool(true), "count": Int(1), "kind": Int(0)}"#,
        1,
    );
    assert_ne!(taken, line, "the deed set");
    let eating = Scene(scene.0.replacen(&line, &taken, 1));
    let line = eating.line("dwarf-0").to_string();
    let hungry = line.replacen(
        r#""Mind": {"#,
        &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "eat")),
        1,
    );
    let eating = Scene(eating.0.replacen(&line, &hungry, 1));
    let balances = |scene: &Scene| {
        let world = scene.play_with(1, &["society"]);
        let balance = |id: &str| value(&world, "Account", scene.slot(id)).unwrap()[0] as i32;
        (balance("dwarf-0"), balance("dwarf-1"))
    };
    let (mason, smith) = balances(&eating);
    assert!(mason < 0 && smith == 0, "{mason}, {smith}");
    let child = eating
        .work_add(r#"(id: "kin", components: {"Kin": {"parent": Signal(Entity("dwarf-1")), "child": Signal(Entity("dwarf-0"))}}),"#);
    let line = child.line("dwarf-0").to_string();
    let young = line.replacen(
        r#""Mind": {"#,
        r#""Youth": {"until": Int(100000)}, "Mind": {"#,
        1,
    );
    let child = Scene(child.0.replacen(&line, &young, 1));
    assert_eq!(balances(&child), (0, mason));
    // Hungry, and with not a coin, it goes for a meal all the same, which
    // its parent pays for (D-392).
    let hungry = child
        .without("coin-0")
        .with("dwarf-0", "Energy", "amount", "Int(200)")
        .with("dwarf-0", "Mind", "task", "Int(0)");
    let dwarf = hungry.slot("dwarf-0");
    let eats = |world: &World| value(world, "Mind", dwarf).unwrap()[0] == word("tasks", "eat");
    assert!(hungry.play_until(60, eats).1);
}

#[test]
fn a_gloomy_dwarf_drinks_an_ale_from_the_stills_store_and_cheers_up() {
    // A dwarf by the still, an ale in its store.
    let scene = Scene::new("needs-still").work_food("ale", "ale", 800, "workshop-4");
    let drank = |mood: i32| {
        let scene = Scene(scene.0.replacen(
            r#""Mood": {}"#,
            &format!(r#""Mood": {{"level": Int({mood})}}"#),
            1,
        ));
        let world = scene.play(200);
        let level = value(&world, "Mood", scene.slot("dwarf-0")).unwrap()[0] as i32;
        (
            values(&world, "Stack")
                .iter()
                .any(|(_, stack)| stack[0] == kind_number("ale")),
            level - mood,
        )
    };
    // A: gloomy: it drinks the ale, and its mood lifts; the more since a
    // mood drifts back by a thousandth of itself (D-439).
    assert_eq!(drank(-600), (false, 394));
    // B: content: it leaves the ale, its mood drifting back by its share
    // of a point too (D-438).
    assert_eq!(drank(600), (true, -138));
}

#[test]
fn a_thirsty_dwarf_with_no_pool_drinks_the_beer_it_carries_or_eats_a_juicy_plum() {
    // A thirsty dwarf with room to eat, its skin empty, no pool (D-153).
    let scene = Scene::new("needs-thirst");
    let water = |scene: &Scene| value(&scene.play(120), "Water", scene.slot("dwarf-0")).unwrap()[0];
    let dry = water(&scene);
    // A: a beer in its pack, holding 700: it drinks it.
    let beer = scene.clone().work_add(&juicy(
        "beer",
        kind_number("barley-beer"),
        1100,
        700,
        Ok("backpack-0"),
    ));
    assert!(water(&beer) > dry + 400, "{} against {dry}", water(&beer));
    // B: a ripe plum lying three tiles off, holding 250: it eats it.
    let plum = scene.work_add(&juicy("plum", kind_number("plum"), 300, 250, Err((20, 13))));
    assert!(water(&plum) > dry + 150, "{} against {dry}", water(&plum));
    // The beer drunk up, its water all in the dwarf: none lost. A stone
    // the dwarf digs may take its slot (D-193).
    assert!(
        value(&beer.play(120), "Stack", beer.slot("beer"))
            .is_none_or(|stack| stack[0] != kind_number("barley-beer"))
    );
}

#[test]
fn a_thirsty_dwarf_too_full_to_eat_drinks_at_the_pool_rather_than_chew_a_plum() {
    // Full, it would chew a plum it could not swallow, its mouth never
    // free to drink: it goes to the pool past it (D-153).
    let scene = Scene::new("needs-thirst")
        .with("dwarf-0", "Energy", "amount", "Int(3000)")
        .work_add(&juicy("plum", kind_number("plum"), 300, 250, Err((18, 12))))
        .work_add(&format!(r#"(id: "well", at: (21, 13), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#, offer("pools")));
    let world = scene.play(240);
    assert!(value(&world, "Water", scene.slot("dwarf-0")).unwrap()[0] > 700);
    assert!(
        value(&world, "Stack", scene.slot("plum")).is_some(),
        "the plum left be"
    );
}

#[test]
fn a_thirsty_dwarf_too_full_to_swallow_what_is_in_its_mouth_takes_it_out_and_drinks() {
    // A thirsty dwarf by a well, its stomach full, a mushroom in its mouth
    // that it cannot swallow: it takes it out, sets it down and drinks
    // (D-247). Before, it stood at the water with its mouth full and went
    // dry.
    let scene = Scene::new("needs-thirst")
        .with("dwarf-0", "Energy", "amount", "Int(3000)")
        .with("dwarf-0-stomach", "Energy", "amount", "Int(3000)")
        .work_add(&format!(
            r#"(id: "chewed", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(800), "most": Int(800)}}, "Attached": {{"to": Signal(Entity("dwarf-0-mouth")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("mushroom")
        ))
        .work_add(&format!(r#"(id: "well", at: (21, 13), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#, offer("pools")));
    let world = scene.play(240);
    let water = value(&world, "Water", scene.slot("dwarf-0")).unwrap()[0];
    // Out of its mouth, not eaten up.
    assert!(value(&world, "Stack", scene.slot("chewed")).is_some());
    assert!(water > 700, "{water}");
}

#[test]
fn a_thirsty_dwarf_whose_full_stomach_takes_a_crumb_a_tick_stops_chewing_and_drinks() {
    // As above, but its body uses a little every tick, more than its
    // heart gives its stomach back: there is always room for a crumb more,
    // and what is in its mouth outlasts the scene. Thirsty past hardship, it goes to drink all the same
    // (D-248). Before, chewing held it at its old task until it died.
    let mut scene = Scene::new("needs-thirst")
        .with("dwarf-0", "Energy", "amount", "Int(3000)")
        .with("dwarf-0-stomach", "Energy", "amount", "Int(2999)")
        .work_add(&format!(
            r#"(id: "chewed", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(3000), "most": Int(3000)}}, "Attached": {{"to": Signal(Entity("dwarf-0-mouth")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("mushroom")
        ))
        .work_add(&format!(r#"(id: "well", at: (21, 13), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#, offer("pools")));
    let line = scene.line("dwarf-0").to_string();
    let burning = line.replacen(
        "\"Exertion\": {}",
        "\"Exertion\": {}, \"Upkeep\": {\"amount\": Int(5), \"every\": Int(1)}",
        1,
    );
    assert_ne!(line, burning);
    scene = Scene(scene.0.replacen(&line, &burning, 1));
    let world = scene.play(240);
    let water = value(&world, "Water", scene.slot("dwarf-0")).unwrap()[0];
    assert!(water > 700, "{water}");
}

#[test]
fn a_cave_goat_drinks_at_the_pool_and_grazes_with_its_jaws_by_its_own_mind() {
    // A goat (D-157): its mind is the goat's, its jaws take what it eats.
    let scene = Scene::new("goat");
    let goat = scene.slot("goat-0");
    // A: thirsty, it drinks at the pool.
    let thirsty = scene.clone().with("goat-0", "Water", "amount", "Int(600)");
    let (_, drank) = thirsty.play_until(600, |world| value(world, "Water", goat).unwrap()[0] > 900);
    assert!(drank, "it drank");
    // B: hungry, it grazes the mushroom, with nothing in hand to drop.
    let hungry = scene.clone().with("goat-0", "Energy", "amount", "Int(600)");
    let mushroom = scene.slot("mushroom-0");
    let (_, grazed) = hungry.play_until(900, |world| value(world, "Stack", mushroom).is_none());
    assert!(grazed, "it ate the mushroom");
}

#[test]
fn a_dwarf_too_laden_to_take_its_food_puts_down_its_blocks() {
    // A hungry dwarf beside a mushroom, its pack laden with stone blocks
    // it fetched to build with, so heavy that its body could bear no
    // mushroom more. Going to eat, it puts the blocks down and eats
    // (D-226). Before, blocks were never ballast (D-125), so a laden
    // dwarf reached for its food every tick and starved: in iteration
    // 11's first run a mason with five blocks died of thirst on a plum.
    let scene = Scene::new("laden-meal");
    // Whether, after two seconds, the mushroom is no longer lying.
    let eaten = |blocks: u32| {
        let scene = scene
            .clone()
            .work_stack("blocks", "stone-block", blocks, "backpack-0");
        let world = scene.play(120);
        // Held, or eaten up and gone.
        value(&world, "Attached", scene.slot("mushroom-0")).is_none_or(|link| link[0] != u32::MAX)
    };
    // A: six blocks: it bears the mushroom besides, and eats.
    assert!(eaten(6));
    // B: eight: the blocks go down, and it eats.
    assert!(eaten(8));
}

#[test]
fn a_laden_dwarf_puts_down_no_key_that_opens_a_lock() {
    // As above, with eight blocks, and before them in its pack a key: to
    // its chest, it keeps it (D-260); opening nothing, a blank, it puts it
    // down with the rest. Before, a treasurer too laden to eat put the key
    // to the colony's coffer down on level 16, and nobody was paid.
    let kept = |opens: &str| {
        let scene = Scene::new("laden-meal")
            .work_stack("key", "brass-key", 1, "backpack-0")
            .work_stack("blocks", "stone-block", 8, "backpack-0")
            .work_add(&format!(
                r#"(id: "chest", at: (15, 11), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(10)}}, "Lock": {{"key": Signal(Entity("key")), "slot": Bool(false)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                kind_number("stalk-chest")
            ));
        let line = scene.line("key").to_string();
        let cut = line.replacen("components: {", &format!("components: {{{opens}"), 1);
        let scene = Scene(scene.0.replacen(&line, &cut, 1));
        let world = scene.play(120);
        value(&world, "Attached", scene.slot("key")).unwrap()[0] == scene.slot("backpack-0")
    };
    assert!(kept(r#""Opens": {"lock": Signal(Entity("chest"))}, "#));
    assert!(!kept(""));
}

#[test]
fn a_hungry_dwarf_with_coins_eats_the_hearths_roast_before_a_mushroom_beside_it() {
    // A hungry dwarf three tiles from the hearth, a roast in its store,
    // a ripe mushroom beside it: what nature gives, raw, is poor fare, so
    // it sets out for the roast, to pay for it (D-321); how much it minds
    // nature's food, and less the hungrier, the mind's own unit test shows
    // (D-327).
    // Fed a little under half: hungry, not starving, so that it minds what
    // it eats (D-327), and hungrier than it is keen to begin on a rock,
    // which it would dig out first (D-482).
    let scene = Scene::new("wild")
        .work_food("roast", "roast", 1200, "workshop-3")
        .with("dwarf-0", "Energy", "amount", "Int(1400)");
    let world = scene.play(10);
    let intent = value(&world, "Intent", scene.slot("dwarf-0")).unwrap();
    let hearth = value(&world, "Tile", scene.slot("workshop-3")).unwrap();
    assert_eq!(intent[1], word("tasks", "eat"));
    assert_eq!((intent[3], intent[4]), (hearth[0], hearth[1]));
    // And weighs it above the mushroom, its next choice, not only kept
    // to by the choice it made before it knew of the mushroom.
    let (score, next) = (intent[9].cast_signed(), intent[11].cast_signed());
    assert!(score > next, "{score} over {next}");
}

#[test]
fn water_drunk_at_a_pool_as_nature_has_it_lowers_the_mood_and_a_wells_does_not() {
    // A dwarf nearly dry by the pool, so that it drinks either way:
    // drinking there, uncleaned, as nature has it, its mood falls; at a
    // well's, clean, it does not (D-322).
    let scene = Scene::new("needs-fill").with("dwarf-0", "Water", "amount", "Int(600)");
    let mood = |scene: &Scene| {
        value(&scene.play(60), "Mood", scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    let (wild, clean) = (mood(&scene), mood(&scene.clone().clean_pools()));
    assert!(wild < 0 && clean > 0, "{wild}, {clean}");
}

#[test]
fn a_dwarf_full_of_water_at_a_pool_as_nature_has_it_takes_no_harm_of_it() {
    // A dwarf at the pool, drinking, as `feel` alone sees it: nearly dry,
    // it drinks the water uncleaned and its mood falls; its body full, it
    // takes none, and its mood keeps (D-399). Before, it fell by the tick
    // all the same: a dwarf with nothing better to do stood at a pool
    // full, and grew miserable there (`y2`).
    let drinking =
        Scene::new("needs-fill").with("dwarf-0", "Drink", "from", r#"Signal(Entity("pool-0"))"#);
    let line = drinking.line("dwarf-0").to_string();
    let at_it = line.replacen(
        r#""Mind": {"#,
        &format!(
            r#""Mind": {{"task": Int({}), "working": Bool(true), "#,
            word("tasks", "drink")
        ),
        1,
    );
    let drinking = Scene(drinking.0.replacen(&line, &at_it, 1));
    let mood = |water: u32| {
        let scene = drinking
            .clone()
            .with("dwarf-0", "Water", "amount", &format!("Int({water})"));
        value(
            &scene.play_with(60, &["feel"]),
            "Mood",
            scene.slot("dwarf-0"),
        )
        .unwrap()[0]
            .cast_signed()
    };
    assert!(mood(600) < 0, "nearly dry, unharmed");
    assert!(mood(2400) >= 0, "full, harmed");
}

#[test]
fn a_drinker_pays_the_price_on_a_wells_tag_into_its_box() {
    // A thirsty dwarf by a well, a coin a draught on its tag: it puts the
    // coin into the well's box from its pack, then drinks (D-326).
    let scene = Scene::new("needs-fill")
        .with("dwarf-0", "Water", "amount", "Int(600)")
        .priced_wells();
    let world = scene.play(60);
    let well = scene.slot("pool-0");
    let boxed: u32 = values(&world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind_number("coin")
                && value(&world, "Attached", *slot).is_some_and(|link| link[0] == well)
        })
        .map(|(_, stack)| stack[1])
        .sum();
    assert_eq!(boxed, 1, "a coin in the box");
    let water = value(&world, "Water", scene.slot("dwarf-0")).unwrap()[0];
    assert!(water > 600, "and it drank");
}

#[test]
fn a_dwarf_draws_from_a_well_only_with_the_coins_for_a_draught() {
    // A thirsty dwarf by a well: with coins it drinks there, paying the
    // draught; with none, it leaves the well be (D-325).
    let scene = Scene::new("needs-fill")
        .with("dwarf-0", "Water", "amount", "Int(600)")
        // A coin in the well's box: there is money in the world (D-521).
        .work_stack("boxed", "coin", 1, "pool-0")
        .priced_wells();
    let drinks = |scene: &Scene| {
        value(&scene.play(5), "Mind", scene.slot("dwarf-0")).unwrap()[0] == word("tasks", "drink")
    };
    assert!(drinks(&scene), "with coins");
    assert!(!drinks(&scene.without("coin-0")), "with none");
}

#[test]
fn a_mushroom_eaten_raw_upsets_the_stomach_and_a_bought_meal_does_not() {
    // The dwarf by the stall, a mushroom three tiles off: a coin short of
    // the price, it eats the mushroom, and its stomach is the worse for
    // it; with the price, it buys a meal and is not (D-340).
    let scene = Scene::new("meal");
    let stomach = |coins: u32| {
        let scene = scene
            .clone()
            .with("coin-0", "Stack", "count", &format!("Int({coins})"));
        value(&scene.play(60), "Health", scene.slot("dwarf-0-stomach")).unwrap()[0]
    };
    assert!(
        stomach(2) < stomach(3),
        "{} under {}",
        stomach(2),
        stomach(3)
    );
}

#[test]
fn a_deep_cut_bleeds_till_it_is_looked_at_and_sewn_up() {
    // D-427: harm of 20 to a dwarf's hand cuts it deep: a wound, not
    // tended, and blood on the floor where it stands, now and then. The
    // other dwarf a healer: it goes to the wounded and tends the cut, and
    // it bleeds no more.
    let hurt = |scene: Scene| {
        let line = scene.line("dwarf-0-hand-0").to_string();
        let cut = line.replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(20)}"#, 1);
        Scene(scene.0.replacen(&line, &cut, 1))
    };
    let scene = hurt(Scene::new("carry-pair"));
    let hand = scene.slot("dwarf-0-hand-0");
    let world = scene.play_with(1, &["injury"]);
    let wound = value(&world, "Wound", hand).unwrap();
    assert_eq!((wound[0], wound[2]), (3, 0), "a deep cut, not tended");
    let systems = ["injury", "tasks", "think", "walk", "place", "grasp"];
    let world = scene.play_with(200, &systems);
    assert!(!values(&world, "Blood").is_empty(), "it bleeds");
    assert_eq!(
        value(&world, "Wound", hand).unwrap()[2],
        0,
        "nobody tends it"
    );
    // A diagnostician who is a suturer too (D-428): it looks at the cut
    // first, then sews it up.
    let roles = (1u32 << word("roles", "suturer")) | (1u32 << word("roles", "diagnostician"));
    let healing = scene
        .clone()
        .with("dwarf-1", "Role", "held", &format!("Int({roles})"));
    let (_, known) = healing.play_until(1200, |world| {
        value(world, "Wound", hand).is_some_and(|wound| wound[3] == 1 && wound[2] == 0)
    });
    assert!(known, "looked at, not yet tended");
    let (world, tended) = healing.play_until(1200, |world| {
        value(world, "Wound", hand).is_some_and(|wound| wound[2] == 1)
    });
    assert!(tended, "the suturer tends it");
    let healer = value(&world, "Mind", healing.slot("dwarf-1")).unwrap();
    assert_eq!(healer[0], word("tasks", "heal"));
    // Were the wounded one of the wild, nobody would go near it (D-584).
    let line = healing.line("dwarf-0").to_string();
    let wild = r#"components: {"Species": {"number": Int(2)}, "#;
    let wild = line.replacen("components: {", wild, 1);
    let world = Scene(healing.0.replacen(&line, &wild, 1)).play(400);
    let healer = value(&world, "Mind", healing.slot("dwarf-1")).unwrap();
    assert!(![word("tasks", "heal"), word("tasks", "diagnose")].contains(&healer[0]));
    assert_eq!(value(&world, "Wound", hand).unwrap()[3], 0);
    // A suturer alone: nobody looks at it, and it is not tended.
    let suturer = scene.with(
        "dwarf-1",
        "Role",
        "held",
        &format!("Int({})", 1u32 << word("roles", "suturer")),
    );
    let world = suturer.play(600);
    assert_eq!(value(&world, "Wound", hand).unwrap()[2], 0, "not looked at");
}

#[test]
fn a_deep_cut_nobody_sews_bleeds_its_dwarf_to_death_the_sooner_in_the_heart() {
    // D-571: a deep cut to the hand, or to the heart, of one alone; and a lesser
    // cut, which closes, but for one to the heart or the head (D-645).
    let died = |part: &str, harm: u32, tended: u32| {
        let scene = Scene::new("carry-pair").needs_without_dwarf(1);
        let id = format!("dwarf-0-{part}");
        let (kind, left) = if harm >= 15 { (3, 9_000) } else { (2, 3_600) };
        let scene = scene.with_wound(&id, kind, left, tended);
        let dwarf = scene.slot("dwarf-0");
        let (world, bled) = scene.play_until(7_000, |world| {
            let notes = values(world, "Note").into_iter();
            notes
                .filter(|(_, note)| note[0] == dwarf && note[2] == 3)
                .count()
                > 0
        });
        let notes = values(&world, "Note").into_iter();
        let told = notes.filter(|(_, note)| note[2] == 36).count();
        (bled, told, world.tick())
    };
    let (limb, heart) = (died("hand-0", 20, 0), died("heart", 20, 0));
    assert_eq!((limb.0, limb.1, heart.0, heart.1), (true, 1, true, 1));
    assert!((700..1200).contains(&heart.2), "in a minute: {}", heart.2);
    let nick = died("head", 10, 0);
    assert!(nick.0 && (3000..3600).contains(&nick.2), "{}", nick.2);
    assert!((3000..6000).contains(&limb.2), "in some four: {}", limb.2);
    // Sewn, neither dies of it; nor of a cut that closes.
    assert!(!died("heart", 20, 1).0);
    assert!(!died("head", 10, 1).0);
    // With another by, who is no healer, it does not: who can sees to it at once,
    // and it is not one's own to do.
    let scene = Scene::new("carry-pair").with_wound("dwarf-0-heart", 3, 9_000, 0);
    let (world, seen_to) = scene.play_until(200, |world| {
        value(world, "Wound", scene.slot("dwarf-0-heart")).is_some_and(|it| it[2] == 1)
    });
    assert!(seen_to);
    let helper = value(&world, "Mind", scene.slot("dwarf-1")).unwrap();
    assert_eq!(helper[0], word("tasks", "heal"));
    assert!(!died("hand-0", 10, 0).0);
}

#[test]
fn each_wound_bleeds_of_its_own_and_one_who_can_sew_sews_itself() {
    // D-571: two deep cuts take a dwarf down sooner than one; and one who can
    // look at a wound and sew it does so, though the wound is its own.
    let cut = |parts: &[&str]| {
        let scene = Scene::new("carry-pair");
        parts.iter().fold(scene, |scene, part| {
            scene.with_wound(&format!("dwarf-0-{part}"), 3, 9_000, 0)
        })
    };
    let bled = |scene: &Scene| {
        let told = |world: &World| {
            let mut notes = values(world, "Note").into_iter();
            notes.any(|(_, note)| note[2] == 36)
        };
        let (world, bled) = scene.play_until(7_000, told);
        (bled, world.tick())
    };
    let (one, two) = (bled(&cut(&["hand-0"])), bled(&cut(&["hand-0", "foot-0"])));
    assert!(one.0 && two.0 && two.1 * 3 < one.1 * 2, "{one:?} {two:?}");
    // Dead, it bleeds no more, and nothing more hurts it.
    let later = cut(&["hand-0", "foot-0"]).play(two.1 + 300);
    let dead = Scene::new("carry-pair").slot("dwarf-0");
    let after = |note: &[u32]| note[0] == dead && u64::from(note[5]) > two.1 + 5;
    let hurt = values(&later, "Note").into_iter();
    assert_eq!(hurt.filter(|(_, note)| after(note)).count(), 0);
    let scene = cut(&["hand-0"]);
    let roles = (1u32 << word("roles", "suturer")) | (1u32 << word("roles", "diagnostician"));
    let sews = scene.with("dwarf-0", "Role", "held", &format!("Int({roles})"));
    let hand = sews.slot("dwarf-0-hand-0");
    let (_, sewn) = sews.play_until(1_200, |world| {
        value(world, "Wound", hand).is_some_and(|wound| wound[2] == 1)
    });
    assert!(sewn, "by its own hand");
}

#[test]
fn a_broken_foot_is_lame_till_it_heals() {
    // D-428: harm of 30 to a foot breaks it: a broken bone, and the foot
    // lame, bearing no weight.
    let scene = Scene::new("carry-pair");
    let line = scene.line("dwarf-0-foot-0").to_string();
    let broken = line.replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(30)}"#, 1);
    let scene = Scene(scene.0.replacen(&line, &broken, 1));
    let foot = scene.slot("dwarf-0-foot-0");
    let world = scene.play_with(2, &["injury"]);
    assert_eq!(value(&world, "Wound", foot).unwrap()[0], 4, "broken");
    assert!(value(&world, "Lame", foot).is_some(), "lame");
}

#[test]
fn what_is_badly_hurt_may_be_lost_for_good_and_is_told_of() {
    // D-620: broken bones are for good more often than not: of an eye, a hand or a
    // foot, and of anything else it is a scar.
    let hurt = |parts: &[&str]| {
        let scene = Scene::new("carry-pair");
        let text = parts.iter().fold(scene.0.clone(), |text, part| {
            let line = scene.line(part).to_string();
            let broken = line.replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(30)}"#, 1);
            text.replacen(&line, &broken, 1)
        });
        let scene = Scene(text);
        let world = scene.play_with(2, &["injury"]);
        let notes = values(&world, "Note").into_iter();
        let told: Vec<u32> = notes.map(|(_, note)| note[2]).collect();
        let of = |who: &str| value(&world, "Maimed", scene.slot(who));
        (of("dwarf-0"), of("dwarf-1"), told)
    };
    // One thing at a time, of each of them.
    let parts = [
        ("eye", 0, 39),
        ("eye-1", 0, 39),
        ("hand-0", 1, 40),
        ("hand-1", 1, 40),
        ("foot-0", 2, 41),
        ("foot-1", 2, 41),
    ];
    let mut lost = [0; 3];
    for (part, field, what) in parts {
        let of = ["dwarf-0", "dwarf-1"].map(|who| format!("{who}-{part}"));
        let (one, other, told) = hurt(&[&of[0], &of[1]]);
        for maimed in [one, other].into_iter().flatten() {
            assert_eq!((maimed[field], maimed[3]), (1, 0), "{part}: {maimed:?}");
            lost[field] += 1;
            assert!(told.contains(&what), "{part}: {told:?}");
        }
    }
    assert!(lost.iter().all(|&many| many > 1), "{lost:?}");
    // What it lost already it does not lose again: a scar more.
    let scene = Scene::new("carry-pair");
    let gone =
        r#""Maimed": {"eye": Bool(true), "hand": Bool(true), "foot": Bool(true)}, "Mind": {"#;
    let mut scars = 0;
    for part in [
        "dwarf-0-eye",
        "dwarf-0-hand-0",
        "dwarf-0-foot-0",
        "dwarf-0-heart",
    ] {
        let text = scene.0.replacen(r#""Mind": {"#, gone, 1);
        let line = scene.line(part).to_string();
        let broken = line.replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(30)}"#, 1);
        let scene = Scene(text.replacen(&line, &broken, 1));
        let world = scene.play_with(2, &["injury"]);
        let maimed = value(&world, "Maimed", scene.slot("dwarf-0")).unwrap();
        assert_eq!(maimed[..3], [1, 1, 1]);
        scars += maimed[3];
    }
    assert!(scars > 0, "{scars}");
}

#[test]
fn what_one_does_and_gets_into_stains_it_and_water_washes_it_off() {
    // D-609: of the ground and of rock, where it digs; of blood, where it bleeds.
    let grime = |world: &World, who: u32| value(world, "Grime", who).unwrap_or_default();
    let scene = Scene::new("camp");
    let all = ["dwarf-0", "dwarf-1", "dwarf-2"].map(|who| scene.slot(who));
    let (_, soiled) = scene.play_until(1500, |world| {
        all.iter()
            .any(|&who| grime(world, who).iter().skip(1).any(|&it| it > 0))
    });
    assert!(soiled, "by its work");
    let bleeds = Scene::new("carry-pair").with_wound("dwarf-0-hand-0", 3, 9000, 0);
    let who = bleeds.slot("dwarf-0");
    let (_, bloody) = bleeds.play_until(600, |world| {
        grime(world, who).first().is_some_and(|&blood| blood > 90)
    });
    assert!(bloody, "by its own blood");
}

#[test]
fn one_stained_all_over_washes_at_a_pool_till_it_is_clean_and_one_a_little_does_not() {
    // D-644: by a pool, with nothing else to do; the water there is as it was.
    let soiled = |blood: u32| {
        let scene = Scene::new("minds-pool");
        let line = scene.line("dwarf-0").to_string();
        let grime = format!(r#"components: {{"Grime": {{"blood": Int({blood})}}, "#);
        Scene(
            scene
                .0
                .replacen(&line, &line.replacen("components: {", &grime, 1), 1),
        )
    };
    let wash = word("tasks", "wash");
    let scene = soiled(900);
    let who = scene.slot("dwarf-0");
    let washes = |world: &World| value(world, "Mind", who).is_some_and(|mind| mind[0] == wash);
    let (_, washed) = scene.play_until(600, washes);
    assert!(washed);
    let (world, clean) = scene.play_until(1200, |world| {
        value(world, "Grime", who).is_some_and(|grime| grime[0] == 0)
    });
    assert!(clean, "{:?}", value(&world, "Grime", who));
    let world = scene.play(u64::from(u32::try_from(world.tick()).unwrap()) + 60);
    assert!(!washes(&world), "and then it lets it be");
    assert!(!soiled(200).play_until(600, washes).1);
}

#[test]
fn one_hurt_sits_and_nurses_it_before_it_goes_on() {
    // D-612: of a blow it was told of a tick ago.
    const NURSES: u32 = 4;
    let hurt = r#"(id: "hurt", components: {"Note": {"who": Signal(Entity("dwarf-2")), "what": Int(1), "when": Int(0), "amount": Int(14)}}),"#;
    let scene = Scene::new("camp").work_add(hurt);
    let who = scene.slot("dwarf-2");
    let log = std::cell::RefCell::new(Vec::new());
    scene.play_until(400, |world| {
        let how = value(world, "Stride", who).map_or(0, |words| words[0]);
        log.borrow_mut().push(how == NURSES);
        false
    });
    let log = log.into_inner();
    let long = log.iter().skip(2).take_while(|nurses| **nurses).count();
    assert!((150..260).contains(&long), "{long}");
}

#[test]
fn a_torch_burnt_low_is_fed_a_log_and_no_lamp_is_refilled_at_a_torch() {
    // D-428: a torch on the hall's floor, a log lying by: burnt down to a
    // hundred ticks' fuel, a hauler carries the log into it and it burns
    // on. Full, a dwarf whose lamp is low takes nothing from it (D-457):
    // a lamp is refilled at a barrel of oil.
    let torch = |fuel: u32| {
        format!(
            r#"(id: "torch", at: (18, 13), components: {{"Torch": {{}}, "Light": {{"radius": Int(5), "fuel": Int({fuel}), "most": Int(9000)}}, "Container": {{"capacity": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    let log = format!(
        r#"(id: "log", at: (16, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("log")
    );
    // The plan in force, as hauling wants (D-128).
    let planned = |scene: Scene| {
        Scene(
            scene
                .0
                .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
        )
    };
    let low = planned(
        // Each with a belt, or the log would be made one (D-516).
        Scene::new("carry-pair")
            .work_belt("belt-0", "dwarf-0")
            .work_belt("belt-1", "dwarf-1")
            .work_add(&torch(100))
            .work_add(&log),
    );
    let slot = low.slot("torch");
    let (_, fed) = low.play_until(1500, |world| {
        value(world, "Light", slot).is_some_and(|light| light[1] > 1000)
    });
    assert!(fed, "the log burnt in it");
    // Of two, the one with the less left is fed first, though another is
    // nearer and before it by slot, and the log is taken off a stockpile
    // for it (D-483): before, a log piled was never carried to a torch.
    let pile = r#"(id: "pile", at: (16, 13), components: {"Mark": {"kind": Int(3), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let darker = torch(1000)
        .replacen(r#"id: "torch""#, r#"id: "darker""#, 1)
        .replacen("(18, 13)", "(21, 13)", 1)
        .replacen("Int(1000)", "Int(0)", 1);
    let two = planned(
        Scene::new("carry-pair")
            .work_belt("belt-0", "dwarf-0")
            .work_belt("belt-1", "dwarf-1")
            .work_add(&torch(4000))
            .work_add(&darker)
            .work_add(pile)
            .work_add(&log),
    );
    let (near, dark) = (two.slot("torch"), two.slot("darker"));
    let left = |world: &World, slot| value(world, "Light", slot).unwrap()[1];
    let (world, lit) = two.play_until(1500, |world| left(world, dark) > 0);
    assert!(lit, "the dark one lit");
    assert!(left(&world, near) < 4000, "the other burnt on, not fed");
    // A lamp low, a torch full.
    let lamp = Scene::new("carry-pair")
        .work_add(&torch(9000))
        .with("dwarf-1", "Light", "fuel", "Int(100)");
    let dwarf = lamp.slot("dwarf-1");
    let torch = lamp.slot("torch");
    let fuel = |world: &World, slot| value(world, "Light", slot).map(|light| light[1]);
    let (world, refilled) = lamp.play_until(1500, |world| fuel(world, dwarf) > Some(100));
    assert!(!refilled, "no lamp refilled at the torch");
    // The torch burnt its own fuel, a tick's each tick, and no more.
    assert_eq!(fuel(&world, torch), Some(9000 - 1500));
}

#[test]
fn a_lamp_burns_only_below_the_surface_out_of_a_torchs_light() {
    // D-457: sixty ticks of burning and nothing else. On the surface a
    // dwarf's lamp burns nothing; a level down, in the dark, a tick's
    // fuel each tick; by a lit torch there, nothing, the torch burning.
    let lamp = |scene: &Scene| {
        let world = scene.play_with(60, &["burn"]);
        value(&world, "Light", scene.slot("dwarf-1")).unwrap()[1]
    };
    let above = Scene::new("carry-pair").with("dwarf-1", "Light", "fuel", "Int(1000)");
    assert_eq!(lamp(&above), 1000, "in daylight");
    let below = above.clone().work_on_level("dwarf-1", 1);
    assert_eq!(lamp(&below), 940, "in the dark below");
    let torch = r#"(id: "torch", at: (18, 13), components: {"Torch": {}, "Light": {"radius": Int(40), "fuel": Int(9000), "most": Int(9000)}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}, "Position": {"x": X(0), "y": Y(0), "z": Int(1)}}),"#;
    let lit = below.clone().work_add(torch);
    assert_eq!(lamp(&lit), 940 + 60, "by a torch");
    let world = lit.play_with(60, &["burn"]);
    assert_eq!(value(&world, "Light", lit.slot("torch")).unwrap()[1], 8940);
}

#[test]
fn lamp_oil_is_poured_into_a_barrel_carried_in_a_can_to_a_torch_and_refills_a_lamp() {
    // D-454: a barrel on the hall's floor. A jar of lampnut oil lying by
    // is carried into it and poured in, the jar gone; an empty can lying
    // by is carried into the barrel, filled, and carried to a torch burnt
    // low, where it is poured in; and a dwarf whose lamp is low refills
    // it at the barrel.
    let barrel = |oil: u32| {
        format!(
            r#"(id: "barrel", at: (20, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Container": {{"capacity": Int(2)}}, "Oil": {{"amount": Int({oil}), "most": Int(45000)}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("barrel"),
            offer("oil")
        )
    };
    let vessel = |id: &str, kind: &str, oil: u32, most: u32| {
        format!(
            r#"(id: "{id}", at: (16, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Oil": {{"amount": Int({oil}), "most": Int({most})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let torch = r#"(id: "torch", at: (18, 13), components: {"Torch": {}, "Light": {"radius": Int(5), "fuel": Int(100), "most": Int(9000)}, "Container": {"capacity": Int(2)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    // The plan in force, as hauling wants (D-128).
    let planned = |scene: Scene| {
        Scene(
            scene
                .0
                .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
        )
    };
    let poured = planned(
        Scene::new("carry-pair")
            .work_add(&barrel(0))
            .work_add(&vessel("jar", "lamp-oil", 4500, 4500)),
    );
    // The water of its lampnuts, spilt by the barrel once it is gone.
    let jar_line = poured.line("jar").to_string();
    let watered = jar_line.replacen(
        r#""Oil":"#,
        r#""Water": {"amount": Int(300), "most": Int(300)}, "Oil":"#,
        1,
    );
    let poured = Scene(poured.0.replacen(&jar_line, &watered, 1));
    let (barrel_slot, jar) = (poured.slot("barrel"), poured.slot("jar"));
    let (world, done) = poured.play_until(1500, |world| {
        value(world, "Oil", barrel_slot).is_some_and(|oil| oil[0] == 4500)
    });
    assert!(done, "the jar poured into the barrel");
    assert!(value(&world, "Stack", jar).is_none(), "the jar gone");
    assert!(
        values(&world, "Puddle")
            .iter()
            .any(|&(puddle, _)| value(&world, "Water", puddle).is_some_and(|water| water[0] == 300)),
        "its water spilt"
    );
    // An empty can lying by is carried into the barrel and filled.
    let filled = planned(
        Scene::new("carry-pair")
            .work_add(&barrel(20000))
            .work_add(&vessel("can", "oil-can", 0, 9000)),
    );
    let can = filled.slot("can");
    let (_, done) = filled.play_until(1500, |world| {
        value(world, "Oil", can).is_some_and(|oil| oil[0] == 9000)
    });
    assert!(done, "the can filled at the barrel");
    // A full can in the barrel is carried to the torch burnt low, and
    // poured in.
    let in_barrel = format!(
        r#"(id: "can", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("barrel")), "how": Int({INSIDE})}}, "Oil": {{"amount": Int(9000), "most": Int(9000)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("oil-can")
    );
    // Carpenters, not miners, who would keep at the rock.
    let carpenter = format!("Int({})", 1u32 << word("roles", "carpenter"));
    let carried = planned(
        Scene::new("carry-pair")
            .work_add(&barrel(20000))
            .work_add(&in_barrel)
            .work_add(torch)
            .with("dwarf-0", "Role", "held", &carpenter)
            .with("dwarf-1", "Role", "held", &carpenter),
    );
    let torch_slot = carried.slot("torch");
    let (_, fed) = carried.play_until(1500, |world| {
        value(world, "Light", torch_slot).is_some_and(|light| light[1] > 5000)
    });
    assert!(fed, "the can poured into the torch");
    let lamp = Scene::new("carry-pair")
        .work_add(&barrel(20000))
        .with("dwarf-1", "Light", "fuel", "Int(100)");
    let (dwarf, barrel_slot) = (lamp.slot("dwarf-1"), lamp.slot("barrel"));
    let (world, refilled) = lamp.play_until(1500, |world| {
        value(world, "Light", dwarf).is_some_and(|light| light[1] > 5000)
    });
    assert!(refilled, "the lamp refilled at the barrel");
    assert!(
        value(&world, "Oil", barrel_slot).unwrap()[0] < 20000,
        "from its oil"
    );
}

#[test]
fn a_lampnut_is_sown_where_it_lies_and_takes_root_a_lampnut_bush() {
    // D-454: a barrel with room for lamp oil and no lampnut bush: a
    // woodcutter sows a lampnut lying on the floor of the first level
    // where it lies, out in the open; it gives its little energy back to
    // the earth and takes root, a lampnut bush, away from the hall.
    let barrel = format!(
        r#"(id: "barrel", at: (20, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Container": {{"capacity": Int(2)}}, "Oil": {{"amount": Int(0), "most": Int(45000)}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("barrel"),
        offer("oil")
    );
    let lampnut = format!(
        r#"(id: "lampnut", at: (33, 24), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Energy": {{"amount": Int(20), "most": Int(400)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("lampnut")
    );
    let woodcutter = format!("Int({})", 1u32 << word("roles", "woodcutter"));
    let scene = Scene::new("carry-pair")
        .work_dig(0, |_| true)
        .work_add(&barrel)
        .work_add(&lampnut)
        .with("dwarf-0", "Role", "held", &woodcutter)
        .with("dwarf-1", "Role", "held", &woodcutter);
    let seed = scene.slot("lampnut");
    let (_, sown) = scene.play_until(1500, |world| value(world, "Sown", seed).is_some());
    assert!(sown, "sown");
    // One sown, then taken up, here put in the barrel, is sown no more.
    let taken = format!(
        r#"(id: "taken", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("barrel")), "how": Int({INSIDE})}}, "Sown": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("lampnut")
    );
    let dug = scene.clone().work_add(&taken);
    let taken = dug.slot("taken");
    let world = dug.play_with(2, &["tasks", "think"]);
    assert!(value(&world, "Sown", taken).is_none(), "sown no more");
    let bush = kind_number("lampnut-bush");
    let (_, rooted) = scene.play_until(3000, |world| {
        values(world, "Tree")
            .iter()
            .any(|(_, tree)| tree[2] == bush)
    });
    assert!(rooted, "a lampnut bush");
}

#[test]
fn the_badly_wounded_lie_in_a_hospital_bed_where_a_cut_is_dressed_from_its_stock() {
    // D-428: a hospital bed in the hall, a bandage in its stock; dwarf-0
    // cut deep goes to lie in it; dwarf-1, a diagnostician and a suturer,
    // looks at the cut and sews it up there, dressed with the bandage,
    // used up.
    let bed = format!(
        r#"(id: "ward", at: (19, 14), components: {{"Bed": {{}}, "Hospital": {{}}, "Container": {{"capacity": Int(4)}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        offer("hospital_beds")
    );
    let bandage = format!(
        r#"(id: "bandage", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("ward")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("bandage")
    );
    let scene = Scene::new("carry-pair").work_add(&bed).work_add(&bandage);
    let line = scene.line("dwarf-0-hand-0").to_string();
    let cut = line.replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(20)}"#, 1);
    let roles = (1u32 << word("roles", "suturer")) | (1u32 << word("roles", "diagnostician"));
    let scene = Scene(scene.0.replacen(&line, &cut, 1)).with(
        "dwarf-1",
        "Role",
        "held",
        &format!("Int({roles})"),
    );
    let (hand, patient) = (scene.slot("dwarf-0-hand-0"), scene.slot("dwarf-0"));
    let (_, lying) = scene.play_until(600, |world| {
        value(world, "Mind", patient).is_some_and(|mind| mind[0] == word("tasks", "convalesce"))
    });
    assert!(lying, "to the hospital bed");
    for t in [300, 800, 1600, 2400] {
        let w = scene.play(t);
        eprintln!(
            "{t}: wound {:?} p {:?} pw {:?} h {:?} hw {:?}",
            value(&w, "Wound", hand),
            value(&w, "Mind", patient),
            value(&w, "Walker", patient).map(|v| v[..3].to_vec()),
            value(&w, "Mind", scene.slot("dwarf-1")),
            value(&w, "Walker", scene.slot("dwarf-1")).map(|v| v[..3].to_vec())
        );
    }
    let (world, dressed) = scene.play_until(2400, |world| {
        value(world, "Wound", hand).is_some_and(|wound| wound[4] == 1)
    });
    assert!(dressed, "dressed from the stock");
    // Something else may have its slot since.
    let bandage = value(&world, "Stack", scene.slot("bandage"));
    let used = bandage.is_none_or(|stack| stack[0] != kind_number("bandage"));
    assert!(used, "used up");
}

#[test]
fn blood_dries_away_and_a_foot_healed_is_lame_no_more() {
    // D-427, D-428: blood with a tick left lying is gone; a broken foot a
    // tick from healed, tended, lame, walks again.
    let blood = r#"(id: "blood", at: (17, 13), components: {"Blood": {"left": Int(1)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let scene = Scene::new("carry-pair").work_add(blood);
    let line = scene.line("dwarf-0-foot-0").to_string();
    let mending = line.replacen(
        r#""Harm": {}"#,
        r#""Harm": {}, "Lame": {}, "Wound": {"kind": Int(4), "left": Int(1), "tended": Bool(true), "known": Bool(true)}"#,
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &mending, 1));
    let foot = scene.slot("dwarf-0-foot-0");
    let world = scene.play_with(2, &["injury"]);
    assert!(values(&world, "Blood").is_empty(), "dried away");
    assert!(value(&world, "Wound", foot).is_none(), "healed");
    assert!(value(&world, "Lame", foot).is_none(), "lame no more");
}

#[test]
fn blood_where_a_bleeder_stays_pools_seen_it_sinks_a_dwarf_and_one_scrubs_it_up() {
    // D-433: a deep cut on a dwarf that stays where it is bleeds again on
    // the blood it shed: one pool, lasting past a drop's while.
    let line = |scene: &Scene| scene.line("dwarf-0-hand-0").to_string();
    let scene = Scene::new("carry-pair");
    let cut = line(&scene).replacen(r#""Harm": {}"#, r#""Harm": {"amount": Int(20)}"#, 1);
    let bleeding = Scene(scene.0.replacen(&line(&scene), &cut, 1));
    let world = bleeding.play_with(400, &["injury"]);
    let pools = values(&world, "Blood");
    assert_eq!(pools.len(), 1, "one pool where it stands");
    assert!(pools[0].1[0] > 1200, "longer than a drop: {:?}", pools);
    // Blood in sight sinks a dwarf's mood; with none, it holds.
    let blood = r#"(id: "blood", at: (17, 13), components: {"Blood": {"left": Int(20000), "much": Int(40), "size": Int(3)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
    let bloody = Scene::new("carry-pair").work_add(blood);
    let mood = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-1");
        value(&scene.play_with(600, &["feel"]), "Mood", dwarf).unwrap()[0] as i32
    };
    let (with, without) = (mood(&bloody), mood(&Scene::new("carry-pair")));
    assert!(
        with < without,
        "blood seen sinks it: {with} against {without}"
    );
    // D-435: every `blood_every` ticks, as the dark does: seen every tick,
    // it sinks it the more.
    let paced = |every: &str| {
        let dwarf = bloody.slot("dwarf-1");
        let world = bloody.play_composed(600, |text| {
            // Over the tuning's, in `feel`'s own settings.
            let own = format!("\"noted_again\": 3600, \"blood_every\": {every}");
            text.replace("\"noted_again\": 3600", &own)
        });
        value(&world, "Mood", dwarf).unwrap()[0] as i32
    };
    assert!(paced("1") < paced("8"), "seen every tick sinks it the more");
    // A dwarf that cares, with no better work, scrubs it up long before
    // it would dry: a chore below work (D-443).
    let caring = bloody
        .with("dwarf-1", "Temper", "care", "Int(1000)")
        .with("dwarf-1", "Temper", "work", "Int(0)");
    let (_, scrubbed) = caring.play_until(1500, |world| values(world, "Blood").is_empty());
    assert!(scrubbed, "scrubbed up");
    // A drop, soon dry of itself, it leaves be (D-443).
    let drop = Scene(caring.0.replacen(
        r#""left": Int(20000), "much": Int(40), "size": Int(3)"#,
        r#""left": Int(1100), "much": Int(1), "size": Int(0)"#,
        1,
    ));
    let (_, scrubbed) = drop.play_until(900, |world| values(world, "Blood").is_empty());
    assert!(!scrubbed, "a drop left to dry");
}

#[test]
fn a_bandage_lying_about_is_carried_into_a_hospital_beds_stock() {
    // D-428: no recipe takes a bandage, but a hospital bed with room in
    // its stock does.
    let bed = format!(
        r#"(id: "ward", at: (19, 14), components: {{"Bed": {{}}, "Hospital": {{}}, "Container": {{"capacity": Int(4)}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        offer("hospital_beds")
    );
    let bandage = format!(
        r#"(id: "bandage", at: (16, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("bandage")
    );
    let scene = Scene::new("carry-pair").work_add(&bed).work_add(&bandage);
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let (ward, item) = (scene.slot("ward"), scene.slot("bandage"));
    let (_, stocked) = scene.play_until(1500, |world| {
        value(world, "Attached", item).is_some_and(|link| link[0] == ward)
    });
    assert!(stocked, "in the hospital bed's stock");
}
