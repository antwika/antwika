//! The colony game.

use super::*;

/// The colony's world file.
fn colony_world() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/colony/data/world.ron"),
    )
    .unwrap()
}

/// `world` with every dwarf starving: its body under a third full.
fn starving(world: &str) -> String {
    [2800, 1900, 2400, 2600, 1700]
        .iter()
        .fold(world.to_string(), |world, energy| {
            world.replace(
                &format!(r#""Energy": {{"amount": Int({energy}), "most": Int(3000)}}"#),
                r#""Energy": {"amount": Int(900), "most": Int(3000)}"#,
            )
        })
}

/// `world` with every dwarf's fat used up (D-91).
fn lean(world: &str) -> String {
    world.replace(
        r#""Energy": {"amount": Int(300), "most": Int(1000)}"#,
        r#""Energy": {"amount": Int(0), "most": Int(1000)}"#,
    )
}

/// How much of `kind` each dwarf's body holds.
fn levels(world: &World, kind: &str) -> Vec<u32> {
    let dwarves = values(world, "Dwarf");
    values(world, kind)
        .into_iter()
        .filter(|(slot, _)| dwarves.iter().any(|(dwarf, _)| dwarf == slot))
        .map(|(_, held)| held[0])
        .collect()
}

/// The tiles of rock in the cave's chunks (D-84).
fn rock(world: &World) -> u32 {
    values(world, "Chunk")
        .iter()
        .map(|(_, chunk)| chunk[4..20].iter().map(|row| row.count_ones()).sum::<u32>())
        .sum()
}

/// Each dwarf's energy.
fn energies(world: &World) -> Vec<u32> {
    levels(world, "Energy")
}

/// How much of a conserved `kind` the whole world holds.
fn energy_in(world: &World, kind: &str) -> u32 {
    values(world, kind).iter().map(|(_, held)| held[0]).sum()
}

/// The energy in the whole world.
fn energy_in_all(world: &World) -> u32 {
    energy_in(world, "Energy")
}

/// `world` without the hands `ids`; what they held lies loose.
fn without_hands(world: &str, ids: &[&str]) -> String {
    let mut world: String = world
        .lines()
        .filter(|line| {
            !ids.iter()
                .any(|id| line.contains(&format!(r#"(id: "{id}""#)))
        })
        .collect::<Vec<_>>()
        .join("\n");
    for id in ids {
        world = world
            .replace(
                &format!(r#""to": Signal(Entity("{id}")), "how": Int(2)"#),
                r#""to": Signal(None), "how": Int(0)"#,
            )
            .replace(
                &format!(r#""by": Signal(Entity("{id}")), "x": X(0), "y": Y(0), "how": Int(2)"#),
                r#""by": Signal(None), "x": X(0), "y": Y(0), "how": Int(0)"#,
            );
    }
    world
}

/// `world` without the entities whose ids start with `prefix`.
fn without(world: &str, prefix: &str) -> String {
    world
        .lines()
        .filter(|line| !line.contains(&format!(r#"(id: "{prefix}"#)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What `slot` is attached to, and how: 0 loose, 1 a part, 2 held, 3
/// inside.
fn link(world: &World, slot: u32) -> (u32, u32) {
    let words = values(world, "Attached")
        .into_iter()
        .find(|(at, _)| *at == slot)
        .unwrap()
        .1;
    (words[0], words[2])
}

/// The body the part `slot` belongs to, however many parts lie between
/// (D-90).
fn body_of(world: &World, slot: u32) -> u32 {
    let links = values(world, "Attached");
    let mut at = slot;
    while let Some((_, words)) = links
        .iter()
        .find(|(part, words)| *part == at && words[2] == 1)
    {
        at = words[0];
    }
    at
}

/// The things of `component` attached to `to` as `how`.
fn attached_to(world: &World, component: &str, to: u32, how: u32) -> usize {
    values(world, component)
        .iter()
        .filter(|(slot, _)| link(world, *slot) == (to, how))
        .count()
}

/// The till's and the larder's slots.
fn stall(world: &World) -> (u32, u32) {
    let market = values(world, "Market")[0].1.clone();
    (market[4], market[2])
}

/// Each dwarf's slot, purse and pick: the things it remembers as its own.
fn dwarves(world: &World) -> Vec<(u32, u32, u32)> {
    let memories = values(world, "Recall");
    let own = |dwarf: u32, kind: &str| {
        let things = values(world, kind);
        memories
            .iter()
            .find(|(_, memory)| {
                memory[0] == dwarf
                    && memory[10] == 1
                    && things.iter().any(|(slot, _)| *slot == memory[2])
            })
            .unwrap()
            .1[2]
    };
    values(world, "Dwarf")
        .into_iter()
        .map(|(slot, _)| (slot, own(slot, "Purse"), own(slot, "Pick")))
        .collect()
}

#[test]
fn dwarves_mine_drink_eat_and_sleep_in_turn() {
    let (mut world, schedule) = start("colony", None);
    let walls = rock(&world);
    let dwarves_count = count(&world, "Dwarf");
    let mut tasks = vec![[false; 6]; dwarves_count];
    // The lowest each dwarf's energy, water and rest fell.
    let mut lowest = [u32::MAX; 3];
    let mut cut = false;
    let water = energy_in(&world, "Water");
    let all = energy_in_all(&world);
    for _ in 0..120 {
        world = run(world, &schedule, vec![], 60);
        for (dwarf, (_, value)) in values(&world, "Dwarf").iter().enumerate() {
            tasks[dwarf][value[0] as usize] = true;
        }
        let hands = values(&world, "Hand");
        cut |= values(&world, "Health").iter().any(|(slot, health)| {
            health[0] < health[1] && hands.iter().any(|(hand, _)| hand == slot)
        });
        for (low, kind) in lowest.iter_mut().zip(["Energy", "Water", "Rest"]) {
            *low = levels(&world, kind).into_iter().fold(*low, u32::min);
        }
        assert_eq!(energy_in(&world, "Water"), water, "nor any water");
        // Energy moves; none is made or lost.
        assert_eq!(energy_in_all(&world), all);
    }
    assert!(
        tasks.iter().all(|seen| seen[..4].iter().all(|&seen| seen)),
        "{tasks:?}"
    );
    // And, lonely, some sought a friend's company (D-92).
    assert!(tasks.iter().any(|seen| seen[5]), "{tasks:?}");
    // Needs are seen to: nobody grows weak from hunger, runs dry, or is
    // so tired it falls asleep where it stands, though a keen worker lets
    // its needs run lower than a lazy one.
    assert!(
        lowest[0] > 750 && lowest[1] > 300 && lowest[2] > 0,
        "{lowest:?}"
    );
    // The blood kept every part fed: none starved or broke (D-90); and
    // now and then a pick slipped and cut a hand, which mends (D-95).
    let broken: Vec<_> = values(&world, "Health")
        .into_iter()
        .filter(|(_, health)| health[0] == 0)
        .collect();
    assert!(broken.is_empty(), "{broken:?}");
    assert!(cut, "no hand was ever cut");
    let parts_fed = values(&world, "Upkeep").len();
    assert!(parts_fed >= 22 * dwarves_count, "{parts_fed}");
    let colony = values(&world, "Colony")[0].1.clone();
    let (mined, dug) = (colony[0], colony[1]);
    assert_eq!(rock(&world), walls - mined);
    // Coins were dug and gathered, and none came from nowhere or went
    // nowhere; with mushrooms growing free, few if any were spent.
    assert!(dug > 0);
    assert_eq!(count(&world, "Coin"), 10 * dwarves_count + dug as usize);
    let held: usize = dwarves(&world)
        .iter()
        .map(|&(_, purse, _)| attached_to(&world, "Coin", purse, 3))
        .sum();
    // The numbers a tick sets, from the world it starts with: the rock
    // mined as of its end, the gold in purses as of its start.
    let world = run(world, &schedule, vec![], 1);
    let mined = values(&world, "Colony")[0].1[0];
    let numbers: Vec<u32> = values(&world, "Number").iter().map(|(_, n)| n[1]).collect();
    assert_eq!(numbers[..2], [mined, held as u32]);
    // A tick later the readouts show them.
    let world = run(world, &schedule, vec![], 1);
    for source in 0..4 {
        assert_eq!(
            readout(&world, source),
            numbers[source as usize].to_string()
        );
    }
}

#[test]
fn paying_takes_coins_out_one_at_a_time_and_the_trader_hands_a_meal_over() {
    let (mut world, schedule) = start("colony", Some(&starving(&colony_world())));
    let (till, larder) = stall(&world);
    let hands: Vec<u32> = values(&world, "Hand")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let trader = values(&world, "Trader")[0].0;
    let (mut trader_holds_meal, mut dwarf_holds_meal) = (false, false);
    let (mut in_till, mut in_hands, mut ever_in_hand) = (0, 0, false);
    while !dwarf_holds_meal {
        world = run(world, &schedule, vec![], 1);
        // Coins reach the till only from hands that held them, one a hand.
        let now = attached_to(&world, "Coin", till, 3);
        assert!(
            now - in_till <= in_hands,
            "{now} from {in_till} by {in_hands}"
        );
        in_till = now;
        in_hands = 0;
        for &hand in &hands {
            let body = body_of(&world, hand);
            in_hands += attached_to(&world, "Coin", hand, 2);
            let meal = attached_to(&world, "Meal", hand, 2) > 0;
            trader_holds_meal |= body == trader && meal;
            dwarf_holds_meal |= body != trader && meal;
        }
        ever_in_hand |= in_hands > 0;
        assert!(world.tick() < 600, "never served");
    }
    assert!(ever_in_hand && trader_holds_meal);
    assert!(in_till >= 3, "a meal costs three at least");
    assert_eq!(attached_to(&world, "Meal", larder, 3), 5);
}

#[test]
fn one_hand_uses_a_purse_on_the_ground_and_no_hands_hold_nothing() {
    // Dwarf 0 has lost the hand that held its purse; dwarf 1 both.
    // No mushrooms grown yet, so food must be bought.
    let world = without_hands(
        &without(&starving(&colony_world()), "mushroom-"),
        &["dwarf-0-hand-0", "dwarf-1-hand-0", "dwarf-1-hand-1"],
    );
    let (mut world, schedule) = start("colony", Some(&world));
    let all = dwarves(&world);
    let (one_handed, handless) = (all[0], all[1]);
    let energy = |world: &World, dwarf: usize| energies(world)[dwarf];
    // The one-handed dwarf carries its purse to the stall, sets it down,
    // pays from it and eats; then it mines with its purse lying by it.
    let mut fed = false;
    let mut carried = false;
    while !fed {
        world = run(world, &schedule, vec![], 1);
        carried |= link(&world, one_handed.1).1 == 2;
        // Its blood, low at 900, rises with a meal digested.
        fed = energy(&world, 0) > 1500;
        assert!(world.tick() < 1200, "never fed");
    }
    assert!(carried, "it carried its purse");
    assert!(attached_to(&world, "Coin", one_handed.1, 3) < 10, "it paid");
    let mut mined = false;
    for _ in 0..1200 {
        world = run(world, &schedule, vec![], 1);
        let dwarf = values(&world, "Dwarf")[0].1.clone();
        mined |= dwarf[0] == 0 && dwarf[1] == 1 && link(&world, one_handed.2).1 == 2;
    }
    assert!(mined, "it mined, its pick in hand");
    // The handless dwarf can take nothing: its purse and pick lie where
    // they fell, and it goes hungry.
    assert_eq!(attached_to(&world, "Coin", handless.1, 3), 10);
    assert_eq!(
        (link(&world, handless.1).1, link(&world, handless.2).1),
        (0, 0)
    );
    assert!(energy(&world, 1) < 1400, "nobody fed it");
}

#[test]
fn dwarves_without_coins_eat_mushrooms() {
    let world = without(&starving(&colony_world()), "coin-");
    let (world, schedule) = start("colony", Some(&world));
    let wild: Vec<u32> = values(&world, "Food")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    // A slot freed by an eaten mushroom may go to one sprouted later, so
    // each counts as eaten the first time its slot is empty.
    let mut eaten = vec![false; wild.len()];
    let mut world = world;
    for _ in 0..60 {
        world = run(world, &schedule, vec![], 10);
        let left = values(&world, "Food");
        for (gone, slot) in eaten.iter_mut().zip(&wild) {
            *gone |= left.iter().all(|(other, _)| other != slot);
        }
    }
    assert!(eaten.iter().all(|&gone| gone), "all three eaten");
}

#[test]
fn meals_cost_more_as_the_larder_empties_and_the_trader_brings_more() {
    // No mushrooms grown yet: starving dwarves buy.
    let (mut world, schedule) = start(
        "colony",
        Some(&without(&starving(&colony_world()), "mushroom-")),
    );
    let market = |world: &World| values(world, "Market")[0].1.clone();
    let stock = |world: &World| attached_to(world, "Meal", stall(world).1, 3);
    world = run(world, &schedule, vec![], 1);
    assert_eq!((stock(&world), market(&world)[0]), (6, 3));
    let mut prices = vec![3];
    while stock(&world) > 2 {
        world = run(world, &schedule, vec![], 1);
        prices.push(market(&world)[0]);
        assert!(world.tick() < 1200, "never sold: {}", stock(&world));
    }
    assert!(
        prices.windows(2).all(|pair| pair[1] >= pair[0]),
        "{prices:?}"
    );
    assert!(*prices.last().unwrap() > 3);
    // With nobody able to pay, no coins and no ore to dig them from, the
    // trader brings meals into a larder of two, one every 600 ticks, and
    // the price falls as it fills.
    let sold_off = ["meal-2", "meal-3", "meal-4", "meal-5", "coin-", "lode-"]
        .iter()
        .fold(colony_world(), |world, gone| without(&world, gone));
    let (world, schedule) = start("colony", Some(&sold_off));
    let world = run(world, &schedule, vec![], 2);
    assert_eq!((stock(&world), market(&world)[0]), (2, 11));
    let world = run(world, &schedule, vec![], 1300);
    assert_eq!((stock(&world), market(&world)[0]), (4, 7));
}

#[test]
fn a_dwarf_that_loses_its_pick_searches_where_it_last_saw_it() {
    // Dwarf 0's pick has been put away in the larder, where it cannot see
    // it; it remembers holding it.
    let world = colony_world().replace(
        r#""Pick": {}, "Attached": {"to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)}"#,
        r#""Pick": {}, "Attached": {"to": Signal(Entity("larder")), "how": Int(3)}"#,
    );
    let (mut world, schedule) = start("colony", Some(&world));
    let (dwarf, _, pick) = dwarves(&world)[0];
    let memory = |world: &World| {
        values(world, "Recall")
            .into_iter()
            .find(|(_, memory)| memory[0] == dwarf && memory[2] == pick)
            .unwrap()
            .1
    };
    let destination = |world: &World| {
        let words = values(world, "Destination")
            .into_iter()
            .find(|(slot, _)| *slot == dwarf)
            .unwrap()
            .1;
        (words[0] as i32, words[1] as i32)
    };
    // It finds the pick gone, and keeps looking round (18, 15).
    for _ in 0..30 {
        world = run(world, &schedule, vec![], 10);
        let known = memory(&world);
        assert_eq!((known[10], known[11]), (1, 1), "its own, and gone");
        let (x, y) = destination(&world);
        assert!((x - 18).abs() <= 1 && (y - 15).abs() <= 1, "{x}, {y}");
    }
    // Someone drops the pick in the cavern: the dwarf sees it, remembers
    // where, and fetches it.
    let attached = world.component_id("Attached").unwrap() as usize;
    let tile = world.component_id("Tile").unwrap() as usize;
    for (component, words) in [(attached, vec![u32::MAX, 0, 0]), (tile, vec![22, 17])] {
        let index = world.sets()[component].view().dense_index(pick).unwrap() as usize;
        let width = words.len();
        world.sets_mut()[component].values_mut()[index * width..][..width].copy_from_slice(&words);
    }
    let hands: Vec<u32> = values(&world, "Hand")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    while !hands.iter().any(|&hand| link(&world, pick) == (hand, 2)) {
        world = run(world, &schedule, vec![], 1);
        assert!(world.tick() < 1200, "never found");
    }
    assert_eq!(memory(&world)[11], 0, "found again");
}

#[test]
fn a_dwarf_with_no_energy_left_lies_where_it_fell_until_another_feeds_it() {
    // With no fat left to draw on either.
    let spent = lean(&colony_world()).replace(
        r#""Energy": {"amount": Int(2800), "most": Int(3000)}"#,
        r#""Energy": {"amount": Int(0), "most": Int(3000)}"#,
    );
    // Alone in the cave, it lies where it fell.
    let alone = (1..5).fold(spent.clone(), |world, other| {
        ["dwarf", "purse", "pick", "coin"]
            .iter()
            .fold(world, |world, prefix| {
                without(&world, &format!("{prefix}-{other}"))
            })
    });
    let (world, schedule) = start("colony", Some(&alone));
    let (dwarf, _, pick) = dwarves(&world)[0];
    let walker = |world: &World| {
        values(world, "Walker")
            .into_iter()
            .find(|(slot, _)| *slot == dwarf)
            .unwrap()
            .1[..2]
            .to_vec()
    };
    let at = walker(&world);
    let world = run(world, &schedule, vec![], 600);
    assert_eq!(walker(&world), at, "it has not moved");
    assert_eq!(values(&world, "Dwarf")[0].1[1], 0, "nor worked");
    assert_eq!(link(&world, pick).1, 2, "its pick still in its hand");
    assert_eq!(energies(&world)[0], 0, "and nobody has fed it");
    // With the others about, one sees it, brings it a mushroom and puts
    // it in its mouth; it eats and gets up.
    let (mut world, schedule) = start("colony", Some(&spent));
    let mut fed_by_another = false;
    while energies(&world)[0] == 0 {
        world = run(world, &schedule, vec![], 1);
        fed_by_another |= values(&world, "Dwarf")
            .iter()
            .any(|(_, dwarf)| dwarf[0] == 4);
        assert!(world.tick() < 1200, "never fed");
    }
    assert!(fed_by_another);
    let world = run(world, &schedule, vec![], 300);
    assert!(energies(&world)[0] > 300, "it ate");
    // And it thinks warmly of the dwarf that fed it.
    let (fallen, _, _) = dwarves(&world)[0];
    let warmest = values(&world, "Regard")
        .iter()
        .filter(|(_, regard)| regard[0] == fallen)
        .map(|(_, regard)| regard[4] as i32)
        .max();
    assert!(warmest >= Some(400), "{warmest:?}");
}

#[test]
fn the_most_pressing_need_comes_first_and_the_next_after_it() {
    // Dwarf 0 is nearly dry and nearly spent with tiredness: thirst,
    // weighing more, wins; once it weighs less, it goes to bed.
    let world = colony_world().replace(
        r#""Water": {"amount": Int(2100), "most": Int(2400)}, "Sweat": {"amount": Int(1), "every": Int(1)}, "Rest": {"amount": Int(2100)"#,
        r#""Water": {"amount": Int(200), "most": Int(2400)}, "Sweat": {"amount": Int(1), "every": Int(1)}, "Rest": {"amount": Int(300)"#,
    );
    let (mut world, schedule) = start("colony", Some(&world));
    let task = |world: &World| values(world, "Dwarf")[0].1[0];
    world = run(world, &schedule, vec![], 2);
    assert_eq!(task(&world), 1, "to drink");
    while task(&world) == 1 {
        world = run(world, &schedule, vec![], 1);
        assert!(world.tick() < 600, "never done drinking");
    }
    // It drank until thirst weighed less than tiredness, then went to bed.
    assert_eq!(task(&world), 3, "then to bed");
    assert!(
        levels(&world, "Water")[0] > 600,
        "{:?}",
        levels(&world, "Water")
    );
}

#[test]
fn each_dwarf_has_its_own_temper_mood_and_regard_for_the_others() {
    let (mut world, schedule) = start("colony", None);
    // Over a long run the lazy dwarf (3) goes to bed sooner, so it keeps
    // more rest than the diligent one (0); working dwarves warm to each
    // other; and moods move off even.
    let mut rested = [0u32; 5];
    let mut moods_seen = Vec::new();
    for _ in 0..240 {
        world = run(world, &schedule, vec![], 30);
        for (total, rest) in rested.iter_mut().zip(levels(&world, "Rest")) {
            *total += rest;
        }
        moods_seen.extend(
            values(&world, "Mood")
                .iter()
                .map(|(_, mood)| mood[0] as i32),
        );
    }
    assert!(rested[3] > rested[0], "{rested:?}");
    assert!(
        values(&world, "Regard")
            .iter()
            .any(|(_, regard)| (regard[4] as i32) > 0),
        "nobody warmed to anybody"
    );
    assert!(moods_seen.iter().any(|&mood| mood > 100));
}

#[test]
fn hardship_sours_a_mood() {
    // Starving, with no fat, no food in the cave and nothing to buy it
    // with.
    let world = ["mushroom-", "coin-", "meal-", "lode-"]
        .iter()
        .fold(lean(&starving(&colony_world())), |world, gone| {
            without(&world, gone)
        });
    let (world, schedule) = start("colony", Some(&world));
    let world = run(world, &schedule, vec![], 300);
    let moods: Vec<i32> = values(&world, "Mood")
        .iter()
        .map(|(_, mood)| mood[0] as i32)
        .collect();
    assert!(moods.iter().all(|&mood| mood < 0), "{moods:?}");
}

#[test]
fn faces_show_moods_and_hearts_show_friends_side_by_side() {
    let (mut world, schedule) = start("colony", None);
    let fonds: Vec<u32> = values(&world, "Fond")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let (mut looks, mut hearts) = (Vec::new(), 0);
    for _ in 0..240 {
        world = run(world, &schedule, vec![], 30);
        looks.extend(values(&world, "Face").iter().map(|(_, face)| face[0]));
        hearts += values(&world, "Hide")
            .iter()
            .filter(|(slot, hide)| fonds.contains(slot) && hide[0] == 0)
            .count();
    }
    looks.sort_unstable();
    looks.dedup();
    assert!(looks.len() > 1, "{looks:?}");
    assert!(hearts > 0, "no heart ever shown");
}

#[test]
fn dwarves_tell_one_another_what_they_know_and_talk() {
    let (mut world, schedule) = start("colony", None);
    let dwarves: Vec<u32> = values(&world, "Dwarf")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let (mut told, mut heard) = (false, false);
    for _ in 0..60 {
        world = run(world, &schedule, vec![], 60);
        // A memory whose `told` names a dwarf: known by hearsay (D-92).
        told |= values(&world, "Recall")
            .iter()
            .any(|(_, recall)| dwarves.contains(&recall[13]));
        heard |= !values(&world, "Heard").is_empty();
        if told && heard {
            break;
        }
    }
    assert!(told && heard, "told {told}, heard {heard}");
}

#[test]
fn what_systems_keep_between_ticks_never_changes_what_happens() {
    // The same colony, digging and walking, run once as one world, and
    // once as a fresh copy each tick, whose lineage is new, so that
    // nothing walk kept carries over (D-86): every tick alike.
    let (world, schedule) = start("colony", None);
    let mut kept = world.clone();
    let mut cold = world;
    for tick in 0..900 {
        kept = run(kept, &schedule, vec![], 1);
        cold = run(cold.clone(), &schedule, vec![], 1);
        assert!(kept == cold, "they parted at tick {tick}");
    }
    let mined = values(&kept, "Colony")[0].1[0];
    assert!(mined > 0, "the ground changed under the cache");
}

#[test]
fn a_dwarf_whose_heart_breaks_dies_and_the_others_grieve() {
    // Dwarf 0's heart broken from the start (D-95).
    let broken = colony_world().replace(
        r#"(id: "dwarf-0-heart", components: {"Heart": {}, "Vital": {}, "Attached": {"to": Signal(Entity("dwarf-0-chest")), "how": Int(1)}, "Health": {"amount": Int(50)"#,
        r#"(id: "dwarf-0-heart", components: {"Heart": {}, "Vital": {}, "Attached": {"to": Signal(Entity("dwarf-0-chest")), "how": Int(1)}, "Health": {"amount": Int(0)"#,
    );
    assert_ne!(broken, colony_world());
    let moods_after = |world: &str| {
        let (mut world, schedule) = start("colony", Some(world));
        let place = |world: &World| values(world, "Walker")[0].1[..2].to_vec();
        let first = place(&world);
        let dead = values(&world, "Dwarf")[0].0;
        let mut said = false;
        for _ in 0..20 {
            world = run(world, &schedule, vec![], 30);
            said |= values(&world, "Utterance")
                .iter()
                .any(|(_, words)| words[0] == dead);
        }
        let moods: i32 = values(&world, "Mood")
            .iter()
            .skip(1)
            .map(|(_, mood)| mood[0] as i32)
            .sum();
        // Grief is noted, of those who saw it (D-102): kind 8, for
        // `other` the dead.
        let grieved = values(&world, "Note")
            .iter()
            .filter(|(_, note)| note[2] == 8 && note[3] == dead)
            .count();
        eprintln!(
            "walker0 {:?} first {first:?} now {:?} dwarf {dead}",
            values(&world, "Walker")[0].0,
            place(&world)
        );
        (place(&world) == first, said, moods, grieved)
    };
    let (stayed, said, grieving, grieved) = moods_after(&broken);
    let (moved, _, content, none) = moods_after(&colony_world());
    assert!(
        grieved > 0 && none == 0,
        "grief noted: {grieved} against {none}"
    );
    assert!(
        stayed && !moved,
        "the dead stay where they fell, the living go"
    );
    assert!(!said, "the dead say nothing");
    assert!(grieving < content, "{grieving} against {content}");
}

#[test]
fn a_miserable_dwarf_lashes_out_and_is_thought_the_worse_of() {
    // Dwarf 0 starts miserable, beside the others (D-95).
    let world = colony_world().replacen(r#""Mood": {}"#, r#""Mood": {"level": Int(-900)}"#, 1);
    let (mut world, schedule) = start("colony", Some(&world));
    let first = values(&world, "Dwarf")[0].0;
    let mut wronged = false;
    for _ in 0..20 {
        world = run(world, &schedule, vec![], 12);
        wronged |= values(&world, "Regard")
            .iter()
            .any(|(_, regard)| regard[2] == first && (regard[4] as i32) < 0);
    }
    assert!(wronged, "nobody thinks the worse of it");
    // The shove is in the story of the one shoved: kind 7, by `first`.
    let shoved = values(&world, "Note")
        .iter()
        .any(|(_, note)| note[2] == 7 && note[3] == first);
    assert!(shoved, "the shove is noted");
}

/// The colony, sown from `seed` instead of its own.
fn seeded(seed: u64) -> (World, antwika_use_cases::wiring::Schedule) {
    let path = "games/colony/compositions/colony.ron";
    let composition = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/compositions/colony.ron"),
    )
    .unwrap();
    let sown = composition.replacen("seed: 1,", &format!("seed: {seed},"), 1);
    assert!(sown.contains(&format!("seed: {seed},")));
    let data = data().with(path, sown.as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    (instance.world, instance.schedule)
}

/// How a colony fared, looked at every ten seconds: its broken vital
/// parts are its dead.
#[derive(Debug, Default)]
struct Fared {
    /// Vital parts broken at the end.
    dead: usize,
    /// Looks at which some dwarf had no water left.
    dry: usize,
    /// Looks at which a dwarf lay spent as it had at the look before.
    left_spent: usize,
    /// The most coins ever in the till.
    paid: usize,
    /// Whether coins were neither made nor lost.
    coins_kept: bool,
}

fn fare(seed: u64, looks: usize) -> (Fared, Vec<i32>) {
    let (mut world, schedule) = seeded(seed);
    let dwarves: Vec<u32> = values(&world, "Dwarf")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let (till, _) = stall(&world);
    let mut fared = Fared {
        coins_kept: true,
        ..Fared::default()
    };
    let mut spent_before: Vec<u32> = Vec::new();
    for _ in 0..looks {
        world = run(world, &schedule, vec![], 600);
        let water = levels(&world, "Water");
        fared.dry += usize::from(water.iter().take(dwarves.len()).any(|&water| water == 0));
        let spent: Vec<u32> = energies(&world)
            .iter()
            .zip(&dwarves)
            .filter(|(energy, _)| **energy == 0)
            .map(|(_, &dwarf)| dwarf)
            .collect();
        fared.left_spent += spent
            .iter()
            .filter(|dwarf| spent_before.contains(dwarf))
            .count();
        spent_before = spent;
        let dug = values(&world, "Colony")[0].1[1];
        fared.coins_kept &= count(&world, "Coin") == 10 * dwarves.len() + dug as usize;
        fared.paid = fared.paid.max(attached_to(&world, "Coin", till, 3));
    }
    let broken: Vec<u32> = values(&world, "Health")
        .iter()
        .filter(|(_, health)| health[0] == 0)
        .map(|(slot, _)| *slot)
        .collect();
    fared.dead = values(&world, "Vital")
        .iter()
        .filter(|(slot, _)| broken.contains(slot))
        .count();
    let moods = values(&world, "Mood")
        .iter()
        .map(|(_, mood)| mood[0] as i32)
        .collect();
    (fared, moods)
}

#[test]
fn the_colony_fares_well_across_seeds() {
    // Five minutes of the colony from each of four seeds, looked at every
    // ten seconds (D-103): nobody dies, runs dry or lies spent at two
    // looks running; coins are neither made nor lost, and spent.
    for seed in 1..=4 {
        let (fared, moods) = fare(seed, 30);
        assert!(
            fared.dead == 0 && fared.dry == 0 && fared.left_spent == 0,
            "seed {seed}: {fared:?}"
        );
        assert!(fared.coins_kept && fared.paid > 0, "seed {seed}: {fared:?}");
        // Their moods are not all at the bottom.
        assert!(
            moods.iter().any(|&mood| mood > -500),
            "seed {seed}: {moods:?}"
        );
    }
}
