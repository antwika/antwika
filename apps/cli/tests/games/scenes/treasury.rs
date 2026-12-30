//! The colony's treasury (D-164): gold struck goes to its coffer, the
//! treasurer pays from it what the colony owes, dwarves pay into it what
//! they owe, wages are shared out by work at each payday, and what one
//! dwarf pays another is taxed.

use super::*;

impl Scene {
    /// The scene with the colony's government's `field` set to `value`.
    fn treasury_polity(self, field: &str, value: u32) -> Self {
        let line = self.line("colony").to_string();
        let changed = line.replacen(
            r#""Polity": {"#,
            &format!(r#""Polity": {{"{field}": Int({value}), "#),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with what the colony owes `dwarf` set to `balance`.
    fn treasury_owes(self, dwarf: &str, balance: i32) -> Self {
        self.with(dwarf, "Account", "balance", &format!("Int({balance})"))
    }

    /// The scene with the colony owing `dwarf` `balance`, its pay
    /// `arrears` paydays in arrears (D-458).
    pub(super) fn treasury_arrears(self, dwarf: &str, balance: i32, arrears: u32) -> Self {
        let line = self.line(dwarf).to_string();
        let from = line.find(r#""Account": {"#).unwrap();
        let to = from + line[from..].find('}').unwrap() + 1;
        let account =
            format!(r#""Account": {{"balance": Int({balance}), "arrears": Int({arrears})}}"#);
        let changed = format!("{}{account}{}", &line[..from], &line[to..]);
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with another coffer of the colony's, `id`, at `at`,
    /// `gold` coins in it and no key cut for it yet (D-459).
    fn treasury_coffer(self, id: &str, at: (i32, i32), gold: u32) -> Self {
        let (x, y) = at;
        let coffer = self
            .line("coffer")
            .replacen(
                r#"(id: "coffer", at: (15, 11)"#,
                &format!(r#"(id: "{id}", at: ({x}, {y})"#),
                1,
            )
            .replacen(r#""Coffer": {}"#, r#""Coffer": {"branch": Bool(true)}"#, 1)
            .replacen(r#"Signal(Entity("coffer-key"))"#, "Signal(None)", 1);
        let coins = self
            .line("treasure")
            .replacen(
                r#"(id: "treasure", at: (15, 11)"#,
                &format!(r#"(id: "{id}-gold", at: ({x}, {y})"#),
                1,
            )
            .replacen(r#"Int(50)"#, &format!("Int({gold})"), 1)
            .replacen(r#"Entity("coffer")"#, &format!(r#"Entity("{id}")"#), 1);
        self.work_add(coffer.trim()).work_add(coins.trim())
    }

    /// The scene with the hand `hand` having put `count` of `kind`,
    /// `item`, into `into` the tick before.
    fn treasury_put(self, hand: &str, item: &str, into: &str, count: u32, kind: &str) -> Self {
        let deed = format!(
            r#""Deed": {{"act": Int(2), "item": Signal(Entity("{item}")), "into": Signal(Entity("{into}")), "done": Bool(true), "count": Int({count}), "kind": Int({})}}"#,
            kind_number(kind)
        );
        let line = self.line(hand).to_string();
        let from = line.find(r#""Deed": {"#).unwrap();
        let to = from + line[from..].find('}').unwrap() + 1;
        let changed = format!("{}{deed}{}", &line[..from], &line[to..]);
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene with `dwarf` at `task`, working at it.
    fn treasury_at(self, dwarf: &str, task: &str) -> Self {
        let line = self.line(dwarf).to_string();
        let changed = line.replacen(
            r#""Mind": {"#,
            &format!(
                r#""Mind": {{"task": Int({}), "working": Bool(true), "#,
                word("tasks", task)
            ),
            1,
        );
        Self(self.0.replacen(&line, &changed, 1))
    }
}

/// The coins inside the entity `id`.
fn treasury_coins(world: &World, scene: &Scene, id: &str) -> u32 {
    let container = scene.slot(id);
    values(world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind_number("coin")
                && value(world, "Attached", *slot).is_some_and(|link| link[0] == container)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}

/// The coffer's key shut up in the coffer: there is one, so none is cut
/// anew (D-521), but nobody has it to pay by.
fn shut_in(scene: &Scene) -> Scene {
    let key = scene.line("coffer-key").to_string();
    let inside = key.replacen(r#"Entity("backpack-0")"#, r#"Entity("coffer")"#, 1);
    assert_ne!(inside, key);
    Scene(scene.0.replacen(&key, &inside, 1))
}

/// What the colony owes `dwarf`, below nothing what it owes the colony.
fn balance(world: &World, scene: &Scene, dwarf: &str) -> i32 {
    value(world, "Account", scene.slot(dwarf)).unwrap()[0] as i32
}

#[test]
fn the_treasurer_pays_a_dwarf_what_the_colony_owes_it_out_of_the_coffer() {
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", 12);
    let world = scene.play(300);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!((coins("backpack-1"), coins("coffer")), (22, 38));
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0, "settled");
    // Its lock opening to no key anybody carries, nobody pays.
    let none = shut_in(&scene);
    let world = none.play(300);
    assert_eq!(treasury_coins(&world, &none, "coffer"), 50);
    assert_eq!(balance(&world, &none, "dwarf-1"), 12);
    // Nor does the treasurer stand at the coffer trying (D-260).
    let task = value(&world, "Mind", none.slot("dwarf-0")).unwrap()[0];
    assert_ne!(task, word("tasks", "pay"));
}

#[test]
fn a_dwarf_with_no_room_for_its_pay_makes_some_and_holds_up_nobody_elses() {
    // D-489: its pack full of stuff and not a coin in it, the pay had no
    // place to go: the treasurer stood by it with the coins in hand for
    // good, and nobody was paid.
    let packed = |kinds: [&str; 6]| {
        let scene = Scene::new("treasury")
            .treasury_owes("dwarf-1", 12)
            .without("coin-1")
            .without("waterskin-1");
        kinds.iter().enumerate().fold(scene, |scene, (at, kind)| {
            scene.work_stack(&format!("stuff-{at}"), kind, 1, "backpack-1")
        })
    };
    let laden = packed([
        "stone",
        "log",
        "timber-plank",
        "limestone",
        "granite",
        "wooden-peg",
    ]);
    let world = laden.play(400);
    assert_eq!(treasury_coins(&world, &laden, "backpack-1"), 12);
    assert_eq!(balance(&world, &laden, "dwarf-1"), 0, "settled");
    // Full of what it never sets down, it is passed over: the coins stay
    // in the coffer, not in the treasurer's hand.
    let stuck = packed([
        "waterskin",
        "waterskin",
        "waterskin",
        "waterskin",
        "waterskin",
        "waterskin",
    ]);
    let world = stuck.play(400);
    assert_eq!(treasury_coins(&world, &stuck, "coffer"), 50);
    assert_eq!(balance(&world, &stuck, "dwarf-1"), 12);
}

/// The paydays `dwarf`'s pay is in arrears.
fn arrears(world: &World, scene: &Scene, dwarf: &str) -> u32 {
    value(world, "Account", scene.slot(dwarf)).unwrap()[10]
}

#[test]
fn pay_owed_a_payday_on_is_in_arrears_until_it_is_paid() {
    // D-458: the colony owes the second dwarf 5, and with only the
    // treasury kept nobody carries it its pay: at the first payday it is
    // a payday in arrears, at the second two; the first dwarf, owed
    // nothing, never.
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", 5);
    let world = scene.play_with(1801, &["society"]);
    assert_eq!(arrears(&world, &scene, "dwarf-1"), 1);
    assert_eq!(arrears(&world, &scene, "dwarf-0"), 0);
    let world = scene.play_with(3601, &["society"]);
    assert_eq!(arrears(&world, &scene, "dwarf-1"), 2);
    // Owed nothing any more, it is in arrears no more.
    let paid = Scene::new("treasury").treasury_arrears("dwarf-1", 0, 2);
    let world = paid.play_with(1, &["society"]);
    assert_eq!(arrears(&world, &paid, "dwarf-1"), 0);
}

#[test]
fn a_dwarf_in_arrears_grows_bitter_the_more_for_each_payday_it_has_waited() {
    // D-458: forty seconds of feeling and nothing else. A dwarf whose
    // pay is a payday in arrears sinks well below one owed nothing, and
    // one two paydays in arrears as far again: 4 every ten ticks for
    // each payday, against a mood that ebbs back a point every eight.
    let mood = |arrears: u32| {
        let scene = Scene::new("treasury").treasury_arrears("dwarf-1", 5, arrears);
        let world = scene.play_with(600, &["feel"]);
        value(&world, "Mood", scene.slot("dwarf-1")).unwrap()[0].cast_signed()
    };
    let (paid, once, twice) = (mood(0), mood(1), mood(2));
    assert!(paid - once >= 100, "a payday in arrears: {paid} {once}");
    assert!(once - twice >= 100, "two: {once} {twice}");
}

#[test]
fn a_dwarf_fetches_its_pay_at_the_coffer_and_the_treasurer_carries_none_out() {
    // D-458: the colony owes the second dwarf 12, a payday in arrears,
    // and has a paymaster: it sets out for its pay itself, and is paid by
    // the coffer. In arrears no more, it does not come again.
    let scene = Scene::new("treasury").treasury_arrears("dwarf-1", 12, 1);
    let task = |world: &World| value(world, "Mind", scene.slot("dwarf-1")).unwrap()[0];
    let (_, fetching) = scene.play_until(300, |world| task(world) == word("tasks", "collect"));
    assert!(fetching, "it goes for its pay");
    let world = scene.play(300);
    assert_eq!(treasury_coins(&world, &scene, "backpack-1"), 22);
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0);
    assert_eq!(arrears(&world, &scene, "dwarf-1"), 0);
    assert_ne!(task(&world), word("tasks", "collect"));
    // The treasurer never left the coffer's side to pay it: it has not
    // been farther from it than the second dwarf's tile, five off.
    let (world, _) = scene.play_until(300, |world| {
        value(world, "Walker", scene.slot("dwarf-0")).unwrap()[0] as i32 > 17
    });
    let treasurer = value(&world, "Walker", scene.slot("dwarf-0")).unwrap();
    assert!(treasurer[0] as i32 <= 17, "at {}", treasurer[0]);
    // With no paymaster, the coffer's lock opening to no key anybody
    // carries, it stays at its work.
    let none = shut_in(&scene);
    let world = none.play(300);
    assert_eq!(balance(&world, &none, "dwarf-1"), 12);
}

#[test]
fn a_thirsty_dwarf_long_unpaid_drinks_before_it_goes_for_its_pay() {
    // D-459: the second dwarf is owed twelve, seven paydays in arrears,
    // and has no water left in it or in its skin; the treasurer by the
    // coffer is not thirsty. It drinks at the pool before it is paid, and
    // is paid after. Before, each payday waited weighed as much again
    // with it, and one seven paydays unpaid stood dry by a coffer nobody
    // came to open.
    let scene = Scene::new("busy-thirst")
        .treasury_arrears("dwarf-1", 12, 7)
        .with("dwarf-0", "Water", "amount", "Int(2400)")
        .with("waterskin-1", "Water", "amount", "Int(0)")
        .with("dwarf-1", "Water", "amount", "Int(0)");
    let thirsty = scene.slot("dwarf-1");
    let (world, drank) =
        scene.play_until(600, |world| value(world, "Water", thirsty).unwrap()[0] > 0);
    assert!(drank, "it drinks");
    assert_eq!(balance(&world, &scene, "dwarf-1"), 12, "before its pay");
    let (_, paid) = scene.play_until(900, |world| balance(world, &scene, "dwarf-1") == 0);
    assert!(paid, "and is paid after");
}

#[test]
fn another_coffer_gets_a_paymaster_with_its_key_who_pays_out_of_it() {
    // D-459: a second coffer five tiles off, twenty coins in it and no
    // key cut for it. The colony appoints the second dwarf, its treasurer
    // being the first, and cuts it the key; owed five, it pays itself
    // out of its own coffer, and the first coffer is not touched.
    let scene = Scene::new("treasury")
        .treasury_coffer("branch", (20, 11), 20)
        .treasury_owes("dwarf-1", 5);
    let world = scene.play(300);
    let branch = scene.slot("branch");
    let key = values(&world, "Opens")
        .into_iter()
        .find(|(_, opens)| opens[0] == branch)
        .map(|(key, _)| key)
        .expect("a key cut for it");
    let pack = value(&world, "Attached", key).unwrap()[0];
    assert_eq!(pack, scene.slot("backpack-1"), "in its paymaster's pack");
    assert_eq!(value(&world, "Lock", branch).unwrap()[0], key);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!((coins("branch"), coins("coffer")), (15, 50));
    assert_eq!(coins("backpack-1"), 15);
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0);
    // What the colony has to pay wages with is what all its coffers
    // hold: with the first empty, the second's twenty are shared out.
    let poor = Scene::new("treasury")
        .treasury_coffer("branch", (20, 11), 20)
        .treasury_at("dwarf-0", "mine");
    let empty = poor.line("treasure").replacen("Int(50)", "Int(0)", 1);
    let poor = Scene(poor.0.replacen(poor.line("treasure"), &empty, 1));
    let world = poor.play_with(1801, &["society"]);
    assert!(
        balance(&world, &poor, "dwarf-0") > 0,
        "a wage of the branch's gold"
    );
}

#[test]
fn the_treasurer_carries_to_another_coffer_what_it_lacks_of_the_pay_owed_there() {
    // D-459: a second coffer, empty, and the colony owes the second
    // dwarf, its paymaster, five: the treasurer takes five from the first
    // coffer and puts them in through the second's slot; and the
    // paymaster has its five, once: out of the second, or, as it stands a
    // moment by the first before it sets out for its own (D-476), out of
    // the treasurer's hand, the five it carried left for the next pay.
    let scene = Scene::new("treasury")
        .treasury_coffer("branch", (20, 11), 0)
        .treasury_owes("dwarf-1", 5);
    let carried = scene
        .play_until(600, |world| treasury_coins(world, &scene, "branch") == 5)
        .1;
    assert!(carried, "five put into the second coffer");
    let world = scene.play(600);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!(coins("coffer") + coins("branch"), 45);
    assert_eq!(coins("backpack-1"), 15);
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0);
    // The treasurer's own account is as it was: coins carried between
    // coffers are neither its dues nor its pay.
    assert_eq!(balance(&world, &scene, "dwarf-0"), 0);
    assert_eq!(coins("backpack-0"), 10);
}

#[test]
fn the_treasurer_pays_itself_too() {
    let scene = Scene::new("treasury").treasury_owes("dwarf-0", 7);
    let world = scene.play(300);
    assert_eq!(treasury_coins(&world, &scene, "backpack-0"), 17);
    assert_eq!(balance(&world, &scene, "dwarf-0"), 0);
}

#[test]
fn a_dwarf_pays_what_it_owes_into_the_coffer_through_its_slot() {
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", -4);
    let world = scene.play(300);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!((coins("backpack-1"), coins("coffer")), (6, 54));
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0);
}

#[test]
fn coins_lying_loose_are_the_colonys_and_hauled_into_its_coffer() {
    // An architect and a mason in a hall, with nothing marked to dig,
    // six coins struck lying in it, and the colony's coffer.
    let lying = |id: &str, kind: &str, count: u32, (x, y): (i32, i32), more: &str| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}{more}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let coffer = format!(
        r#", "Coffer": {{}}, {}, "Container": {{"capacity": Int(1000)}}"#,
        offer("coffer")
    );
    let scene = Scene::new("plan-pair")
        .work_add(&lying("struck", "coin", 6, (21, 13), ""))
        .work_add(&lying("coffer", "stone-coffer", 1, (18, 13), &coffer));
    let world = scene.play(600);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!(coins("coffer"), 6);
    assert_eq!(coins("backpack-0") + coins("backpack-1"), 20, "none kept");
}

#[test]
fn at_payday_the_treasury_shares_out_its_free_gold_by_the_work_done() {
    // The first works the whole minute, the second half of it: the
    // treasury keeps nothing back.
    let scene = Scene::new("treasury").treasury_at("dwarf-0", "mine");
    let world = scene.play_with(1801, &["society"]);
    assert_eq!(balance(&world, &scene, "dwarf-0"), 50);
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0, "no work, no wage");
    // Its dwarves half-way thrifty and with nothing put by, it keeps an
    // eighth in reserve, and pays the rest (D-567); and what it owes
    // already it does not pay twice (D-165).
    let reserve = scene
        .clone()
        .with("dwarf-0", "Temper", "thrift", "Int(9)")
        .with("dwarf-1", "Temper", "thrift", "Int(9)");
    let world = reserve.play_with(1801, &["society"]);
    assert_eq!(balance(&world, &reserve, "dwarf-0"), 44);
    let owed = scene.treasury_owes("dwarf-1", 30);
    let world = owed.play_with(1801, &["society"]);
    assert_eq!(balance(&world, &owed, "dwarf-0"), 20);
}

#[test]
fn what_one_dwarf_pays_another_is_taxed_to_the_colony() {
    // The first dwarf's hand put ten coins into the second's purse.
    let scene = Scene::new("treasury")
        .treasury_polity("tax", 100)
        .treasury_put("dwarf-0-hand-1", "coin-0", "backpack-1", 10, "coin");
    let world = scene.play_with(1, &["society"]);
    assert_eq!(balance(&world, &scene, "dwarf-1"), -1, "a tenth of ten");
}

/// The colony's running counts for the scorecard (D-186): the coins
/// paid out in wages, and those one dwarf paid another.
fn wages_and_traded(world: &World, scene: &Scene) -> (u32, u32) {
    let polity = value(world, "Polity", scene.slot("colony")).unwrap();
    (polity[10], polity[11])
}

#[test]
fn the_colony_counts_the_wages_it_pays() {
    // The first works the whole minute: at payday it earns the coffer's
    // free gold, 50, and the colony counts it.
    let scene = Scene::new("treasury").treasury_at("dwarf-0", "mine");
    let world = scene.play_with(1801, &["society"]);
    assert_eq!(wages_and_traded(&world, &scene), (50, 0));
}

#[test]
fn the_colony_counts_the_coins_one_dwarf_pays_another() {
    // Ten coins into the second's pack count as traded; into the
    // coffer, as dues, they do not.
    let paid = |into: &str| {
        let scene =
            Scene::new("treasury").treasury_put("dwarf-0-hand-1", "coin-0", into, 10, "coin");
        let world = scene.play_with(1, &["society"]);
        wages_and_traded(&world, &scene).1
    };
    assert_eq!(paid("backpack-1"), 10);
    assert_eq!(paid("coffer"), 0);
}

#[test]
fn a_thing_its_owner_puts_into_anothers_pack_is_the_others() {
    let given = |into: &str| {
        let scene =
            Scene::new("treasury").treasury_put("dwarf-0-hand-1", "pick-0", into, 1, "pick");
        let world = scene.play_with(1, &["society"]);
        value(&world, "Owner", scene.slot("pick-0")).unwrap()[0] == scene.slot("dwarf-1")
    };
    assert!(given("backpack-1"));
    // Into its own pack, it keeps it.
    assert!(!given("backpack-0"));
}

/// The number of the scene's recipe that makes `kind`.
fn recipe_making(scene: &Scene, kind: &str) -> u32 {
    let makes = format!(r#""makes": Int({}),"#, kind_number(kind));
    let line = scene
        .0
        .lines()
        .find(|line| line.contains(r#""Recipe": {"#) && line.contains(&makes))
        .unwrap();
    let from = line.find(r#""number": Int("#).unwrap() + r#""number": Int("#.len();
    line[from..].split(')').next().unwrap().parse().unwrap()
}

#[test]
fn what_a_dwarf_makes_for_itself_is_its_own_and_no_work_for_a_wage() {
    // A dwarf with two steel bars by the anvil makes itself a steel pick.
    let scene = Scene::new("work-forge").work_stack("bars-0", "steel-bar", 2, "backpack-0");
    let world = scene.play(1500);
    let tool = value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[7];
    assert_eq!(
        value(&world, "Stack", tool).unwrap()[0],
        kind_number("steel-pick")
    );
    assert_eq!(
        value(&world, "Owner", tool).unwrap()[0],
        scene.slot("dwarf-0"),
        "its own"
    );
    // It worked for the colony, mining, the ticks it did not make it.
    let worked = value(&world, "Account", scene.slot("dwarf-0")).unwrap()[1];
    assert!(worked > 0 && worked < 1500 - 180, "{worked}");
}

#[test]
fn a_dwarf_pays_the_colony_what_the_makings_of_what_it_makes_itself_are_worth() {
    // A jeweller done setting a garnet in a silver ring, worth 10 and 6.
    let scene = Scene::new("mend");
    let ring = recipe_making(&scene, "garnet-ring");
    let line = scene.line("dwarf-0").to_string();
    let changed = line
        .replacen(
            r#""Mind": {"#,
            &format!(
                r#""Mind": {{"task": Int({}), "make": Int({ring}), "#,
                word("tasks", "craft")
            ),
            1,
        )
        .replacen(r#""Crafting": {}"#, r#""Crafting": {"done": Int(1)}"#, 1);
    let scene = Scene(scene.0.replacen(&line, &changed, 1));
    let world = scene.play_with(2, &["society"]);
    assert_eq!(balance(&world, &scene, "dwarf-0"), -16);
}

/// The number of the mint among the workshops.
fn treasury_mint() -> usize {
    let workshops = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/data/content/workshops.ron"),
    )
    .unwrap();
    workshops
        .lines()
        .filter(|line| line.trim_start().starts_with("(name: \""))
        .position(|line| line.contains("(name: \"mint\""))
        .unwrap()
}

/// The colony's coffer, lying at `(17, 12)`.
fn treasury_coffer() -> String {
    format!(
        r#"(id: "coffer", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Coffer": {{}}, {}, "Container": {{"capacity": Int(1000)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone-coffer"),
        offer("coffer")
    )
}

#[test]
fn a_smith_mints_copper_bars_into_coins_for_the_coffer() {
    // A smith at the mint with two copper bars, the coffer beside it.
    let scene = Scene::new("mend")
        .with(
            "workshop-1",
            "Workshop",
            "number",
            &format!("Int({})", treasury_mint()),
        )
        .work_stack("bars", "copper-bar", 2, "backpack-0")
        .work_add(&treasury_coffer());
    let (world, minted) =
        scene.play_until(1500, |world| treasury_coins(world, &scene, "coffer") >= 6);
    assert!(minted, "{}", treasury_coins(&world, &scene, "coffer"));
}

#[test]
fn a_smith_mints_no_bar_that_a_pick_asked_for_aloud_takes() {
    // In `pick-want`, the first miner a smith, by a mint, its anvil across
    // the hall, with three copper bars and a tool handle, the coffer by.
    // With a steel pick, the second miner wants no copper pick, and the
    // smith mints the bars. With a plain pick, it asks aloud for a copper
    // pick, faster, which the anvil makes of three copper bars and a
    // handle (D-180): the smith mints none of the bars (D-189) and makes
    // the pick. Before, the mint took every bar while the coffer held
    // fewer than sixty, and no copper pick was made.
    let mint = format!(
        r#"(id: "mint", at: (15, 11), components: {{"Workshop": {{"number": Int({})}}, "Container": {{"capacity": Int(100)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        treasury_mint()
    );
    let coffer = treasury_coffer().replacen("at: (17, 12)", "at: (18, 13)", 1);
    let base = Scene::new("pick-want").with(
        "dwarf-0",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", "smith")),
    );
    let anvil = base.line("workshop-1").to_string();
    let far = anvil.replacen("at: (16, 12)", "at: (20, 13)", 1);
    let scene = Scene(base.0.replacen(&anvil, &far, 1))
        .work_add(&mint)
        .work_add(&coffer)
        .work_stack("bars", "copper-bar", 3, "backpack-0")
        .work_stack("handle", "tool-handle", 1, "backpack-0");
    let steel = format!("Int({})", kind_number("steel-pick"));
    let world = scene
        .clone()
        .with("pick-1", "Stack", "kind", &steel)
        .play(900);
    assert_eq!(super::work::work_count(&world, "copper-bar").0, 0, "minted");
    assert_eq!(super::work::work_count(&world, "copper-pick").0, 0);
    let world = scene.play(900);
    assert_eq!(super::work::work_count(&world, "copper-pick").0, 1, "made");
}

#[test]
fn a_dwarf_with_a_purse_of_its_own_is_paid_into_it_not_its_pack() {
    // The second has a purse of its own in its pack (D-174).
    let purse = format!(
        r#"(id: "purse", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(1000)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(Entity("backpack-1")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("purse")
    );
    let scene = Scene::new("treasury")
        .work_add(&purse)
        .treasury_owes("dwarf-1", 12);
    let world = scene.play(300);
    assert_eq!(treasury_coins(&world, &scene, "purse"), 12);
    assert_eq!(
        treasury_coins(&world, &scene, "backpack-1"),
        10,
        "its old coins where they were"
    );
}

#[test]
fn a_treasurer_thirsty_past_hardship_drinks_before_it_pays() {
    // The treasurer has the colony's twelve coins in hand to pay the
    // other dwarf across the hall, and a pool beside it; it is thirsty
    // past hardship. A need past hardship breaks an errand (D-204): it
    // drinks first, the coins still in hand. Not so thirsty, it pays
    // first. Before, coins in hand held it to paying, whatever it
    // needed, and a treasurer paying one it could not reach did not
    // stop to drink beside water (D-197).
    // The coins in its working hand, its pick in its pack.
    let scene = Scene::new("busy-thirst").treasury_owes("dwarf-1", 12);
    let pick = scene.line("pick-0").to_string();
    let packed = pick.replacen(
        r#""Attached": {"to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)}"#,
        &format!(r#""Attached": {{"to": Signal(Entity("backpack-0")), "how": Int({INSIDE})}}"#),
        1,
    );
    let scene = Scene(scene.0.replacen(&pick, &packed, 1)).work_add(&format!(
        r#"(id: "wages", components: {{"Stack": {{"kind": Int({}), "count": Int(12)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("coin")
    ));
    // Paying wages (task 20), twelve agreed, to the other.
    let line = scene.line("dwarf-0").to_string();
    let errand = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        r#""Mind": {"task": Int(20), "price": Int(12), "aid": Signal(Entity("dwarf-1"))"#,
        1,
    );
    let paying = Scene(scene.0.replacen(&line, &errand, 1));
    let treasurer = paying.slot("dwarf-0");
    // Whether, when it first has more water than it began with, the other
    // is still unpaid, its ten coins in its pack.
    let drank_first = |scene: &Scene| {
        let start = value(&scene.play(0), "Water", treasurer).unwrap()[0];
        let (world, drank) = scene.play_until(600, |world| {
            value(world, "Water", treasurer).unwrap()[0] > start
        });
        assert!(drank, "it drinks in the end");
        treasury_coins(&world, scene, "backpack-1") == 10
    };
    assert!(drank_first(&paying), "drinks first");
    let less = paying
        .clone()
        .with("dwarf-0", "Water", "amount", "Int(1500)");
    assert!(!drank_first(&less), "pays first");
}

#[test]
fn the_keeper_carries_the_coins_in_a_wells_box_to_the_coffer_and_retags_it() {
    // A well in the hall, three coins in its box and nothing on its tag,
    // the second dwarf its keeper: it goes to the well, puts on the tag
    // what a draught fetches now, and carries the coins to the coffer
    // (D-328). A miner leaves the well be.
    let scene = Scene::new("treasury")
        .well_at((19, 13))
        .with("well", "Pool", "price", "Int(0)")
        .work_stack("well-coins", "coin", 3, "well");
    let keeper = scene.clone().with(
        "dwarf-1",
        "Role",
        "held",
        &format!("Int({})", 1 << word("roles", "keeper")),
    );
    let kept = |scene: &Scene| {
        let world = scene.play(600);
        let coins = |id| treasury_coins(&world, scene, id);
        let tag = value(&world, "Pool", scene.slot("well")).unwrap()[1];
        (coins("well"), coins("coffer"), tag)
    };
    assert_eq!(kept(&keeper), (0, 53, 1));
    // A well with only its tag behind: retagged, it wants nothing more.
    let tag_only = Scene::new("treasury")
        .well_at((19, 13))
        .with("well", "Pool", "price", "Int(0)")
        .with(
            "dwarf-1",
            "Role",
            "held",
            &format!("Int({})", 1 << word("roles", "keeper")),
        );
    assert_eq!(kept(&tag_only), (0, 50, 1));
    // A well with a price on its tag, if not what a draught fetches now,
    // and no coins in its box: not worth the walk; its tag is put right
    // when its coins are taken out (D-341).
    let stale = Scene::new("treasury")
        .well_at((19, 13))
        .with("well", "Pool", "price", "Int(5)")
        .with(
            "dwarf-1",
            "Role",
            "held",
            &format!("Int({})", 1 << word("roles", "keeper")),
        );
    assert_eq!(kept(&stale), (0, 50, 5));
    // The coins in and the well wanting nothing, it is done keeping.
    let done = keeper.play(900);
    assert_ne!(
        value(&done, "Mind", keeper.slot("dwarf-1")).unwrap()[0],
        word("tasks", "keep")
    );
    assert_eq!(kept(&scene), (3, 50, 0));
}

#[test]
fn a_debt_over_the_limit_a_whole_term_is_accused() {
    // The second dwarf owes the colony 100, over the limit the colony
    // votes, none having earned wages: from the first payday it is over,
    // and a term on it is accused, a crime with no victim but the colony
    // (D-330).
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", -100);
    let accused = |ticks: u64| {
        values(&scene.play_with(ticks, &["society"]), "Crime")
            .iter()
            .filter(|(_, crime)| crime[0] == scene.slot("dwarf-1") && crime[2] == u32::MAX)
            .count()
    };
    assert_eq!(accused(18_000), 0, "not yet a term over");
    assert_eq!(accused(19_900), 1, "a term over");
    // And not again at the next payday, while it waits for the judge.
    assert_eq!(accused(21_700), 1, "once");
}

#[test]
fn an_inmate_is_let_out_of_the_cell_once_its_time_is_served_still_owing() {
    // The second dwarf in the cell till the 1,000th tick, owing 10: at the
    // payday after, its time served, it is let out, and still owes the
    // colony what it did (D-331).
    let scene = Scene::new("treasury").with(
        "dwarf-1",
        "Account",
        "balance",
        r#"Int(-10), "sentence": Int(2), "until": Int(1000)"#,
    );
    let account = value(
        &scene.play_with(1801, &["society"]),
        "Account",
        scene.slot("dwarf-1"),
    )
    .unwrap();
    assert_eq!(account[8], 0, "let out");
    assert_eq!(account[0] as i32, -10, "still owing");
}

#[test]
fn the_colonys_coins_lying_loose_are_carried_to_the_coffer_while_blocks_are_asked_for() {
    // The coffer's hall with a mason's bench, the plan in force and a bed
    // marked that waits on blocks, stones lying to make them of, asked
    // for (D-286), and three of the colony's coins lying loose: they are
    // carried to the coffer all the same, asked for by the treasury
    // (D-337). Before, while the stones waited, the coins lay where they
    // fell; in iteration 95's run 47 of the colony's 50 lay so, and the
    // dwarves had none to buy their food and water with.
    let loose = |id: &str, kind: &str, count: u32, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let scene = Scene::new("treasury")
        .work_add(r#"(id: "mason", at: (18, 12), components: {"Workshop": {"number": Int(2)}, "Container": {"capacity": Int(100)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#)
        .work_add(&loose("stones", "stone", 2, (20, 13)))
        .work_add(&loose("lost", "coin", 3, (16, 13)))
        .work_add(r#"(id: "bed-mark", at: (15, 13), components: {"Mark": {"kind": Int(1), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#);
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    // In by the 100th tick, while the stones are still asked for; before,
    // only once they were in the mason's store.
    let world = scene.play(100);
    assert_eq!(treasury_coins(&world, &scene, "coffer"), 53);
}

#[test]
fn the_colony_asks_a_keeper_for_each_well_whose_box_holds_coins() {
    // D-328: a well in the manager's hall, coins in its box: the keeper's
    // calling asks for one hand, of one well; its box empty and its price
    // set, none.
    let well =
        Scene::new("roles-manager")
            .well_at((19, 13))
            .work_stack("well-coins", "coin", 3, "well");
    let keeper = |world: &World| value(world, "Calling", well.slot("calling-keeper")).unwrap();
    assert_eq!(keeper(&well.play_with(1, &["tasks"]))[1..3], [1, 1]);
    let empty = Scene::new("roles-manager").well_at((19, 13));
    let keeper = |world: &World| value(world, "Calling", empty.slot("calling-keeper")).unwrap();
    assert_eq!(keeper(&empty.play_with(1, &["tasks"]))[1..3], [0, 1]);
}

#[test]
fn the_colony_asks_a_trade_for_all_there_is_to_make_at_every_workshop_of_it() {
    // D-488: five mushrooms lie by two stills, whose stores want four of
    // ale: four to make and two to make them at. Before, however many
    // mushrooms and stills, one of each. And of four grown trees, as
    // many to fell at once as leave the logs four torches burnt low want
    // besides those kept ahead: three, where two were the most.
    let still = |id: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Workshop": {{"number": Int(4)}}, "Container": {{"capacity": Int(100)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        )
    };
    let mushrooms = format!(
        r#"(id: "crop", at: (20, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(5)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("mushroom")
    );
    let one = Scene::new("roles-manager")
        .work_add(&still("still-a", (18, 14)))
        .work_add(&mushrooms);
    let brewing = |scene: &Scene| {
        value(
            &scene.play_with(1, &["tasks"]),
            "Calling",
            scene.slot("calling-brewer"),
        )
        .unwrap()[1..3]
            .to_vec()
    };
    assert_eq!(brewing(&one), [4, 1]);
    let two = one.work_add(&still("still-b", (21, 14)));
    assert_eq!(brewing(&two), [4, 2]);

    let mut wood = Scene::new("roles-manager").work_add(&format!(
        r#"(id: "timber", components: {{"Timber": {{"log": Int({}), "logs": Int(3), "work": Int(300)}}}}),"#,
        kind_number("log")
    ));
    for at in 0..4 {
        let x = 17 + at;
        wood = wood.work_add(&format!(
            r#"(id: "torch-{at}", at: ({x}, 13), components: {{"Torch": {{}}, "Light": {{"radius": Int(5), "fuel": Int(100), "most": Int(9000)}}, "Container": {{"capacity": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ));
        wood = wood.work_add(&format!(
            r#"(id: "tree-{at}", at: ({x}, 14), components: {{"Tree": {{"stage": Int(2), "age": Int(0), "kind": Int({})}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("tree")
        ));
    }
    let world = wood.play_with(1, &["tasks"]);
    let felling = value(&world, "Calling", wood.slot("calling-woodcutter")).unwrap();
    assert_eq!(felling[1], 3);
}

#[test]
fn the_treasurer_paying_coin_after_coin_does_not_hop_at_each() {
    // D-496: its hand takes the coins for one dwarf's pay after another's
    // out of the coffer, as it stands by it, and it paused with a hop as
    // each was picked up (D-476), without end where many waited.
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", 45);
    let treasurer = scene.slot("dwarf-0");
    let pauses = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let paid = |world: &World| {
        let task = value(world, "Mind", treasurer).unwrap()[0];
        let hold = value(world, "Destination", treasurer).unwrap()[4];
        if task == word("tasks", "pay") {
            pauses.borrow_mut().insert(hold);
        }
        balance(world, &scene, "dwarf-1") == 0
    };
    let (_, done) = scene.play_until(1000, paid);
    assert!(done, "both paid");
    assert_eq!(pauses.into_inner().len(), 1, "no pause at the coffer");
}

#[test]
fn a_dwarf_owed_more_since_its_pay_began_is_paid_that_too() {
    // D-496: the treasurer has paid the four coins it began with, and a
    // coin more has come due since. Before, it stood by the dwarf with
    // nothing left to pay it, and neither ever left.
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", 1);
    let line = scene.line("dwarf-0").to_string();
    let paid = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        &format!(
            r#""Mind": {{"task": Int({}), "working": Bool(true), "paid": Int(4), "price": Int(4), "aid": Signal(Entity("dwarf-1"))"#,
            word("tasks", "pay")
        ),
        1,
    );
    assert_ne!(line, paid, "mid-pay");
    let scene = Scene(scene.0.replacen(&line, &paid, 1));
    let world = scene.play(300);
    assert_eq!(balance(&world, &scene, "dwarf-1"), 0, "settled");
    assert_eq!(treasury_coins(&world, &scene, "coffer"), 49, "once");
}

/// The scene with `count` of `kind`, `id`, in the working hand of
/// `dwarf-0`, its pick put in its pack.
pub(super) fn in_hand(scene: Scene, id: &str, kind: &str, count: u32) -> Scene {
    let hand = r#""to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)"#;
    let pack = r#""to": Signal(Entity("backpack-0")), "how": Int(3)"#;
    let put_away = Scene(scene.0.replacen(hand, pack, 1));
    assert_ne!(put_away.0, scene.0, "its pick in hand");
    put_away.work_add(&format!(
        r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int({count})}}, "Attached": {{{hand}}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number(kind)
    ))
}

#[test]
fn the_colonys_coins_in_hand_with_nobody_to_pay_go_back_into_the_coffer() {
    // D-459, D-496: the treasurer by its coffer, two of the colony's coins
    // in its hand to put back. Before, with no price to pay, it stood with
    // them for good.
    let scene = in_hand(Scene::new("treasury"), "pay", "coin", 2);
    let line = scene.line("dwarf-0").to_string();
    let back = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        &format!(
            r#""Mind": {{"task": Int({}), "aid": Signal(Entity("coffer"))"#,
            word("tasks", "pay")
        ),
        1,
    );
    assert_ne!(line, back);
    let scene = Scene(scene.0.replacen(&line, &back, 1));
    let world = scene.play(60);
    assert_eq!(treasury_coins(&world, &scene, "coffer"), 52);
}

#[test]
fn a_dwarf_that_owes_more_than_it_carries_pays_that_and_goes_on_with_its_day() {
    // D-505: it owes fourteen and has ten; dropped in through the slot, it
    // stands by the coffer no longer. And its ledger has it (D-509).
    let scene = Scene::new("treasury").treasury_owes("dwarf-1", -14);
    let world = scene.play(600);
    assert_eq!(treasury_coins(&world, &scene, "coffer"), 60);
    let slot = scene.slot("dwarf-1");
    assert_ne!(
        value(&world, "Mind", slot).unwrap()[0],
        word("tasks", "settle")
    );
    let account = value(&world, "Account", slot).unwrap();
    assert_eq!((balance(&world, &scene, "dwarf-1"), account[13]), (-4, 10));
}

#[test]
fn a_ledger_keeps_what_a_dwarf_made_and_drew_and_the_colony_its_turnover() {
    // D-509: a payday's wages made, and drawn at the coffer after.
    let scene = Scene::new("treasury").treasury_at("dwarf-0", "mine");
    let world = scene.play_with(1801, &["society"]);
    let account = value(&world, "Account", scene.slot("dwarf-0")).unwrap();
    assert_eq!((account[11], account[12]), (50, 0));
    let polity = values(&world, "Polity")[0].1.clone();
    assert_eq!(polity[polity.len() - 2..], [0, 50], "that day's turnover");
    let owed = Scene::new("treasury").treasury_owes("dwarf-1", 5);
    let drawn = owed.play(600);
    let account = value(&drawn, "Account", owed.slot("dwarf-1")).unwrap();
    assert_eq!(account[12], 5);
}

#[test]
fn a_well_right_by_the_coffer_is_emptied_into_it() {
    // D-505: the keeper stood by both for good, its hand never told what to
    // do with either.
    let scene = Scene::new("treasury")
        .well_at((16, 11))
        .with("well", "Pool", "price", "Int(0)")
        .work_stack("well-coins", "coin", 3, "well")
        .with(
            "dwarf-1",
            "Role",
            "held",
            &format!("Int({})", 1 << word("roles", "keeper")),
        );
    let world = scene.play(600);
    let coins = |id| treasury_coins(&world, &scene, id);
    assert_eq!((coins("well"), coins("coffer")), (0, 53));
}

#[test]
fn a_dwarf_with_no_room_for_a_coin_is_in_no_arrears_and_does_not_wait_for_its_pay() {
    // D-525: a pack of one place, its flask in it. Before, it stood by the
    // coffer for good, the bitterer every payday.
    let owed = Scene::new("treasury")
        .treasury_owes("dwarf-1", 5)
        .without("coin-1");
    let full = owed
        .clone()
        .with("backpack-1", "Container", "capacity", "Int(1)");
    let after = |scene: &Scene| arrears(&scene.play_with(1801, &["society"]), scene, "dwarf-1");
    assert_eq!((after(&owed), after(&full)), (1, 0));
    let collects = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-1");
        let task = |world: &World| value(world, "Mind", dwarf).unwrap()[0];
        scene
            .play_until(300, |world| task(world) == word("tasks", "collect"))
            .1
    };
    assert!(collects(&owed) && !collects(&full));
}
