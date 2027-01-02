//! The dwarf colony, as a plugin: its component types and its systems,
//! which its crates hold (D-431).
#![forbid(unsafe_code)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
use antwika_abi::{ABI_VERSION, export_plugin};

pub use colony_core::{appeal, chronicle, components, district, strain};

/// Every system of the colony, from the crate that holds it.
static SYSTEMS: [SystemEntry; 36] = [
    colony_land::SEASONS_SYSTEM,
    colony_land::MAPS_SYSTEM,
    colony_tasks::TASKS_SYSTEM,
    colony_land::MARKET_SYSTEM,
    colony_land::SPROUT_SYSTEM,
    colony_mood::TALK_SYSTEM,
    colony_mood::FACES_SYSTEM,
    colony_land::DIG_SYSTEM,
    colony_mood::FEEL_SYSTEM,
    colony_mood::HEED_SYSTEM,
    colony_craft::CRAFT_SYSTEM,
    colony_society::ROLES_SYSTEM,
    colony_plan::PLAN_SYSTEM,
    colony_plan::DISTRICTS_SYSTEM,
    colony_tasks::THINK_SYSTEM,
    colony_body::BURN_SYSTEM,
    colony_society::PRACTICE_SYSTEM,
    colony_body::INJURY_SYSTEM,
    colony_body::SLIP_SYSTEM,
    colony_body::GRIME_SYSTEM,
    colony_body::WEAR_SYSTEM,
    colony_mood::UNWIND_SYSTEM,
    colony_body::ARRIVE_SYSTEM,
    colony_body::AGING_SYSTEM,
    colony_body::FRAY_SYSTEM,
    colony_body::MELEE_SYSTEM,
    colony_land::DELVE_SYSTEM,
    colony_land::GROVE_SYSTEM,
    colony_mood::DISCOVER_SYSTEM,
    colony_mood::APPEAL_SYSTEM,
    colony_mood::SMELL_SYSTEM,
    colony_mood::MUSE_SYSTEM,
    colony_mood::MOURN_SYSTEM,
    colony_land::COMPOST_SYSTEM,
    colony_land::STRAIN_SYSTEM,
    colony_society::SOCIETY_SYSTEM,
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_colony"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&colony_core::SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{Run, run_system, spawned};
    use colony_core::*;
    use std::sync::Arc;

    /// The colony's system named `name` (D-156).
    fn system(name: &str) -> Arc<dyn System> {
        load_alone(descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == name)
            .unwrap()
    }

    /// `rows` of a component, each a slot and its words.
    fn rows<const N: usize>(rows: [(u32, Vec<u32>); N]) -> Vec<(u32, Vec<u32>)> {
        rows.to_vec()
    }

    #[test]
    fn every_system_that_writes_fails_without_its_written_columns() {
        // Sprout and compost write nothing, so they have nothing to miss.
        // Each given
        // its settings, that it gets as far as its columns (D-390).
        let all = load_alone(descriptor).unwrap().systems;
        let writes = |name: &str| !["sprout", "compost"].contains(&name);
        for each in all.iter().filter(|each| writes(&each.descriptor().name)) {
            let config = tuning::given::config(&each.descriptor().name);
            assert!(run_system(each.as_ref(), &[], &mut [], 0, &config).is_err());
        }
    }

    #[test]
    fn without_a_colony_dig_does_nothing() {
        let dig = system("dig");
        let ran = Run::of(dig.as_ref())
            .run(0, &tuning::given::config("dig"))
            .unwrap();
        assert_eq!(ran.commands, vec![]);
    }

    #[test]
    fn an_urge_comes_from_the_setting_of_its_name() {
        // D-390: from the composition; one changed, that one; one
        // missing or out of range, none.
        let given = tuning::given::of("tasks");
        let urges = Urges::of(&given).unwrap();
        assert_eq!((urges.thirst, urges.social), (1000, 500));
        let parched = Urges::of(|key| {
            if key == "thirst" {
                Some(3000)
            } else {
                given(key)
            }
        });
        assert_eq!(parched.map(|urges| urges.thirst), Ok(3000));
        assert_eq!(Urges::of(|_| Some(i64::MIN)), Err(tuning::UNTUNED));
        assert_eq!(Urges::of(|_| None), Err(tuning::UNTUNED));
    }

    #[test]
    fn a_need_grows_with_the_square_of_how_empty_the_body_is_of_it() {
        assert_eq!(
            [2, 1, 0].map(|amount| urgency(amount, 2, 1000)),
            [0, 250, 1000]
        );
    }

    #[test]
    fn a_need_is_weighed() {
        assert_eq!(urgency(0, 2, 700), 700);
    }

    #[test]
    fn a_body_that_holds_none_of_a_thing_needs_none() {
        assert_eq!(urgency(5, 0, 1000), 0);
    }

    /// Something scoring `score`, at `at`.
    fn scoring(task: u32, at: (i32, i32), score: i32) -> Choice {
        Choice {
            task,
            at: Some(at),
            score,
            ..Choice::WORK
        }
    }

    #[test]
    fn a_dwarf_turns_from_what_it_does_only_to_what_outscores_it_by_more_than_its_inertia() {
        let drink = |score| scoring(DRINK, (1, 1), score);
        let work = Choice {
            score: 150,
            ..Choice::WORK
        };
        let doing = |drink| choose(&[work, drink], &work, (10, 150));
        assert_eq!((doing(drink(160)), doing(drink(161))), (work, drink(161)));
    }

    #[test]
    fn with_nothing_to_choose_a_dwarf_works() {
        let work = choose(&[], &scoring(DRINK, (1, 1), 0), (10, 150));
        assert_eq!((work.task, work.score), (MINE, 150));
    }

    #[test]
    fn a_dwarf_is_at_the_same_task_only_at_the_same_place() {
        let drink = scoring(DRINK, (1, 1), 0);
        assert!(drink.same(&scoring(DRINK, (1, 1), 5)));
        assert!(!drink.same(&scoring(DRINK, (2, 1), 0)));
    }

    #[test]
    fn a_dwarf_is_at_the_same_feeding_only_of_the_same_patient() {
        let feed = |aid| Choice {
            task: FEED,
            aid,
            ..Choice::WORK
        };
        assert!(feed(3).same(&feed(3)));
        assert!(!feed(3).same(&feed(4)));
    }

    /// The colony's settings, as the composition gives `tasks` (D-390),
    /// in the order of the vocabulary's settings.
    fn settings() -> Settings {
        let mut settings: Settings = [0; words::settings::NAMES.len()];
        for (value, name) in settings.iter_mut().zip(words::settings::NAMES) {
            let key = name.strip_suffix("_urge").unwrap_or(name);
            *value = tuning::given::setting("tasks", key)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap();
        }
        settings
    }

    /// The setting named `name` of those a mind reads.
    fn setting(name: &str) -> i32 {
        let at = words::settings::NAMES.iter().position(|&it| it == name);
        settings()[at.unwrap()]
    }

    /// What the colony's own rules (D-117) offer a dwarf sensing `given`
    /// at one place.
    fn choices(given: &[(u32, i32)], place: Place) -> Vec<Choice> {
        let policy = policy::colony();
        let mut senses = policy.senses();
        for &(sensor, value) in given {
            sense(&mut senses, sensor, value);
        }
        policy.make_sense(&mut senses, &settings());
        let weighing = Weighing {
            senses,
            places: vec![place],
        };
        weighing.choices(&policy, &settings())
    }

    /// What [`choices`] offers, by task and score.
    fn offered(given: &[(u32, i32)], place: Place) -> Vec<(u32, i32)> {
        choices(given, place)
            .iter()
            .map(|choice| (choice.task, choice.score))
            .collect()
    }

    /// A place of the set `set` sensed so.
    fn place(set: u32, sensed: &[(u32, i32)]) -> Place {
        let mut place = Place {
            set,
            at: Some((0, 0)),
            ..Place::NOWHERE
        };
        for &(sensor, value) in sensed {
            sense(&mut place.senses, sensor, value);
        }
        place
    }

    #[test]
    fn a_dwarf_would_work_nowhere_in_particular_as_much_as_it_is_driven_to() {
        assert_eq!(
            offered(
                &[(sensors::WORK_DRIVE, 150), (sensors::CAN_MINE, 1)],
                Place::NOWHERE
            ),
            vec![(MINE, 150)]
        );
        // With no rock to mine, none (D-128).
        assert_eq!(
            offered(&[(sensors::WORK_DRIVE, 150)], Place::NOWHERE),
            vec![]
        );
    }

    #[test]
    fn a_dwarf_would_drink_at_a_pool_wet_enough_by_its_thirst_less_the_way_and_its_distaste() {
        let drink = |water, clean| {
            let pool = place(
                places::POOLS,
                &[
                    (place_sensors::WATER, water),
                    (place_sensors::AWAY, 1),
                    (place_sensors::CLEAN, clean),
                ],
            );
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::WATER_HELD, 945),
                    (sensors::WATER_HELD_MOST, 1000),
                ],
                pool,
            )
        };
        assert_eq!((drink(199, 1), drink(200, 1)), (vec![], vec![(DRINK, 2)]));
        // Water as nature has it, uncleaned: less what it would rather not
        // (D-322).
        assert_eq!(drink(200, 0), vec![(DRINK, 2 - setting("wild"))]);
    }

    #[test]
    fn a_need_weighs_the_square_of_how_empty_the_body_is_of_it() {
        // Thirst, with the colony's weight of 1,000: half empty, a quarter
        // of the weight; empty, all of it; the water in a skin counts.
        let thirst = |held, most| {
            // A well's, clean (D-322).
            let pool = place(
                places::POOLS,
                &[(place_sensors::WATER, 200), (place_sensors::CLEAN, 1)],
            );
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::WATER_HELD, held),
                    (sensors::WATER_HELD_MOST, most),
                ],
                pool,
            )
        };
        assert_eq!(thirst(500, 1000), vec![(DRINK, 250)]);
        assert_eq!(thirst(0, 1000), vec![(DRINK, 1000)]);
    }

    #[test]
    fn a_dwarf_would_buy_a_meal_by_its_hunger_less_the_price_by_its_thrift_and_the_way() {
        let stall = place(
            places::STALL,
            &[(place_sensors::PRICE, 3), (place_sensors::AWAY, 1)],
        );
        let eats = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 858),
            (sensors::FED_MOST, 1000),
            (sensors::THRIFT, 2),
        ];
        assert_eq!(offered(&eats, stall), vec![(EAT, 13)]);
    }

    #[test]
    fn a_dwarf_eats_only_with_a_mouth_and_a_hand() {
        let stall = place(places::STALL, &[]);
        let eats = |hand| {
            offered(
                &[(sensors::HAS_MOUTH, 1), (sensors::HAS_WORKER, hand)],
                stall,
            )
        };
        assert_eq!((eats(0), eats(1)), (vec![], vec![(EAT, 0)]));
    }

    #[test]
    fn a_meal_costs_its_price() {
        let eats = [(sensors::HAS_MOUTH, 1), (sensors::HAS_WORKER, 1)];
        let stall = place(places::STALL, &[(place_sensors::PRICE, 3)]);
        let prices: Vec<u32> = choices(&eats, stall)
            .iter()
            .map(|meal| meal.price)
            .collect();
        assert_eq!(prices, vec![3]);
    }

    #[test]
    fn a_dwarf_would_eat_a_ripe_free_mushroom_by_its_hunger_less_the_way_and_its_distaste() {
        let eats = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 936),
            (sensors::FED_MOST, 1000),
        ];
        let mushroom = |ripe| {
            let sensed = [
                (place_sensors::RIPE, ripe),
                (place_sensors::FREE, 1),
                (place_sensors::AWAY, 1),
            ];
            offered(&eats, place(places::MUSHROOMS, &sensed))
        };
        // Less what it would rather not eat of nature's, raw (D-321), less
        // a quarter of its hunger, 4 (D-327).
        assert_eq!(
            (mushroom(0), mushroom(1)),
            (vec![], vec![(EAT, 3 - setting("wild") + 1)])
        );
        // Starving, it minds nothing: its hunger is all its score.
        let starving = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 0),
            (sensors::FED_MOST, 1000),
        ];
        let sensed = [
            (place_sensors::RIPE, 1),
            (place_sensors::FREE, 1),
            (place_sensors::AWAY, 1),
        ];
        assert_eq!(
            offered(&starving, place(places::MUSHROOMS, &sensed)),
            vec![(EAT, 999)]
        );
    }

    #[test]
    fn a_dwarf_would_sleep_in_a_free_bed_by_its_weariness_less_the_way() {
        let bed = |free| {
            let sensed = [(place_sensors::FREE, free), (place_sensors::AWAY, 1)];
            let weary = [
                (sensors::RESTED, 929),
                (sensors::RESTED_MOST, 1000),
                (sensors::SLOTH, 1000),
            ];
            offered(&weary, place(places::BEDS, &sensed))
        };
        assert_eq!((bed(0), bed(1)), (vec![], vec![(SLEEP, 4)]));
    }

    #[test]
    fn a_dwarf_would_feed_one_fallen_it_noticed_by_its_care_and_half_its_warmth_less_the_way() {
        let feeds = [
            (sensors::HAS_WORKER, 1),
            (sensors::MUSHROOMS_KNOWN, 1),
            (sensors::CARE_DRIVE, 5),
        ];
        let fallen = |noticed| {
            let sensed = [
                (place_sensors::SAME_LEVEL, 1),
                (place_sensors::NOT_ME, 1),
                (place_sensors::UNAIDED, 1),
                (place_sensors::NOTICED, noticed),
                (place_sensors::WARMTH, 4),
                (place_sensors::AWAY, 1),
            ];
            offered(&feeds, place(places::FALLEN, &sensed))
        };
        assert_eq!((fallen(0), fallen(1)), (vec![], vec![(FEED, 6)]));
    }

    #[test]
    fn a_dwarf_wholly_unwound_would_play_no_game() {
        // D-387: a game beside it, a friend's, on its level: worn down a
        // little, it would play; wholly unwound, not. Before, a game's joy
        // and warmth outweighed all at no boredom, and four friends far
        // below played on until three starved.
        let game = |leisure| {
            let sensed = [
                (place_sensors::SAME_LEVEL, 1),
                (place_sensors::JOY, 10),
                (place_sensors::WARMTH, 500),
            ];
            offered(
                &[
                    (sensors::LEISURE, leisure),
                    (sensors::LEISURE_MOST, 1000),
                    (sensors::SLOTH, 700),
                ],
                place(places::GAMES, &sensed),
            )
        };
        assert!(!game(900).is_empty(), "worn down a little, it plays");
        assert!(game(1000).is_empty(), "wholly unwound, it does not");
    }

    #[test]
    fn a_dwarf_would_seek_a_friend_by_its_loneliness_less_the_way_and_the_climb() {
        // On another level, a friend is a climb away, and sought still
        // (D-196); before, only one on its own level was.
        let friend = |climb| {
            let sensed = [
                (place_sensors::SAME_LEVEL, i32::from(climb == 0)),
                (place_sensors::AWAY, 1),
                (place_sensors::CLIMB, climb),
            ];
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::COMPANY, 900),
                    (sensors::COMPANY_MOST, 1000),
                ],
                place(places::FRIEND, &sensed),
            )
        };
        assert_eq!((friend(0), friend(10)), (vec![(CHAT, 4)], vec![(CHAT, -6)]));
    }

    #[test]
    fn a_dwarf_would_rather_craft_than_mine() {
        let recipe = place(places::RECIPES, &[(place_sensors::AWAY, 1)]);
        assert_eq!(
            offered(&[(sensors::WORK_DRIVE, 150)], recipe),
            vec![(CRAFT, 150 + settings()[2] - 1)]
        );
    }

    #[test]
    fn an_architect_would_draft_as_a_trade_builds_with_its_roles_bonus() {
        // D-444: the drafting table to an architect, and a site to one
        // whose trade builds it, each a tile away: the role's bonus in
        // both. Without it in drafting, building and felling came first
        // and the plan, drafted by the architect alone, starved the miners.
        let near = |set: u32| place(set, &[(place_sensors::SUITS, 1), (place_sensors::AWAY, 1)]);
        let score = |set: u32, task: u32| {
            offered(&[(sensors::WORK_DRIVE, 150)], near(set))
                .into_iter()
                .find(|&(offered, _)| offered == task)
                .unwrap()
                .1
        };
        // And more by `draft_eager`, as the miners' work waits on it
        // (D-446).
        let eager = words::settings::NAMES
            .iter()
            .position(|&name| name == "draft_eager")
            .map(|at| settings()[at])
            .unwrap();
        assert!(eager > 0);
        assert_eq!(
            score(places::DRAFTING, DRAFT),
            score(places::SITES, BUILD) + eager
        );
    }

    /// A choice the rule `rule` offers, scoring `score`.
    fn offering(rule: u32, score: i32) -> Choice {
        Choice {
            rule,
            score,
            ..Choice::WORK
        }
    }

    #[test]
    fn a_dwarf_thinks_of_the_rule_it_chose_then_the_two_others_that_offer_most() {
        let chosen = offering(0, 1);
        let choices = [chosen, offering(1, 2), offering(2, 4), offering(3, 3)];
        assert_eq!(
            thinking(&choices, &chosen),
            Thought {
                habit: u32::MAX,
                first: 0,
                first_score: 1,
                second: 2,
                second_score: 4,
                third: 3,
                third_score: 3,
            }
        );
    }

    #[test]
    fn a_dwarf_thinks_of_a_rule_by_the_best_it_offers() {
        let chosen = offering(0, 1);
        let choices = [chosen, offering(1, 2), offering(1, 5)];
        let thought = thinking(&choices, &chosen);
        assert_eq!((thought.second, thought.second_score), (1, 5));
        assert_eq!((thought.third, thought.third_score), (u32::MAX, 0), "none");
    }

    fn thing(slot: u32) -> Entity {
        Entity::new(slot, 0)
    }

    /// The stall with buyer 9 and seller 8, owed 5, if each, a meal 4 in
    /// the larder if `stocked`, and a stack of coins 6 in the till 7 if
    /// `coins`.
    fn counter(buyer: bool, seller: bool, stocked: bool, coins: bool) -> Counter {
        Counter {
            buyer: buyer.then_some((9, None)),
            seller: seller.then_some((8, 5)),
            stocked: stocked.then_some(4),
            till: thing(7),
            coins: coins.then_some(6),
        }
    }

    fn grip(act: u32, item: u32, into: Entity, count: u32) -> Grip {
        Grip {
            act,
            item: thing(item),
            into,
            count,
        }
    }

    #[test]
    fn the_trader_hands_a_meal_it_holds_to_its_buyer() {
        let stall = counter(true, false, false, false);
        let put = grip(PUT, 4, thing(9), 0);
        assert_eq!(serving(Some((4, MEAL)), stall, thing), put);
        // A stone nobody waits for goes back into the till.
        assert_eq!(
            serving(Some((4, STONE)), stall, thing),
            grip(PUT, 4, thing(7), 0)
        );
    }

    #[test]
    fn the_trader_takes_a_ware_its_buyer_paid_for_from_the_till_and_hands_it_over() {
        // Buyer 9 paid for ware 3, a stone, in the till.
        let stall = Counter {
            buyer: Some((9, Some(3))),
            ..counter(false, false, true, false)
        };
        assert_eq!(serving(None, stall, thing), grip(TAKE, 3, Entity::NONE, 0));
        assert_eq!(
            serving(Some((3, STONE)), stall, thing),
            grip(PUT, 3, thing(9), 0)
        );
        // Another ware in hand goes back first.
        assert_eq!(
            serving(Some((2, STONE)), stall, thing),
            grip(PUT, 2, thing(7), 0)
        );
    }

    #[test]
    fn the_trader_with_nothing_in_hand_takes_a_meal_from_its_larder_for_its_buyer() {
        let take = grip(TAKE, 4, Entity::NONE, 0);
        let stall = |stocked| counter(true, false, stocked, false);
        assert_eq!(serving(None, stall(true), thing), take);
        assert_eq!(
            serving(None, stall(false), thing),
            IDLE,
            "none in the larder"
        );
    }

    #[test]
    fn the_trader_with_nobody_to_serve_waits() {
        assert_eq!(
            serving(None, counter(false, false, true, true), thing),
            IDLE
        );
    }

    #[test]
    fn the_trader_takes_what_a_seller_is_owed_from_its_till_before_serving_a_buyer() {
        // A seller and a buyer, with coins in the till and without.
        let take = grip(TAKE, 6, Entity::NONE, 5);
        let meal = grip(TAKE, 4, Entity::NONE, 0);
        assert_eq!(serving(None, counter(true, true, true, true), thing), take);
        assert_eq!(serving(None, counter(true, true, true, false), thing), meal);
    }

    #[test]
    fn the_trader_hands_coins_it_holds_to_the_seller_or_puts_them_back_in_the_till() {
        let paid = grip(PUT, 6, thing(8), 0);
        let back = grip(PUT, 6, thing(7), 0);
        assert_eq!(
            serving(Some((6, COIN)), counter(false, true, false, false), thing),
            paid
        );
        assert_eq!(
            serving(Some((6, COIN)), counter(false, false, false, false), thing),
            back
        );
    }

    /// A memory of a thing of its own seen at (3, 4), found gone since if
    /// `gone`.
    fn own(gone: bool) -> Option<Recall> {
        Some(Recall {
            gone,
            mine: true,
            x: 3,
            y: 4,
            ..Recall::default()
        })
    }

    #[test]
    fn a_thing_of_its_own_lies_where_it_saw_it_unless_gone() {
        assert_eq!((lying(own(false)), lying(own(true))), (Some((3, 4)), None));
    }

    #[test]
    fn a_thing_of_its_own_gone_is_lost_where_it_last_saw_it() {
        assert_eq!(
            (lost_at(own(false)), lost_at(own(true))),
            (None, Some((3, 4)))
        );
    }

    #[test]
    fn dwarves_without_a_walker_or_destination_are_left_alone() {
        let dwarf = Mind::default().to_words();
        let tasks = system("tasks");
        let ran = Run::of(tasks.as_ref())
            .with(Mind::NAME, Mind::WORDS, &rows([(0, dwarf.clone())]))
            .run(2, &tuning::given::config("tasks"))
            .unwrap();
        assert_eq!(ran.value(Mind::NAME, 0).unwrap(), &dwarf[..]);
    }

    /// Runs `feel` for dwarf 0, which heard `heard` last tick and feels
    /// as `regards` say: its Mood and the Regards after, and what it
    /// spawned.
    fn feel(heard: &[Heard], regards: &[(u32, Regard)]) -> (Mood, Option<Regard>, Vec<Regard>) {
        let feel = system("feel");
        let heard: Vec<(u32, Vec<u32>)> = (50..).zip(heard.iter().map(Heard::to_words)).collect();
        let regards: Vec<(u32, Vec<u32>)> = regards
            .iter()
            .map(|(slot, regard)| (*slot, regard.to_words()))
            .collect();
        let ran = Run::of(feel.as_ref())
            .with(
                Mind::NAME,
                Mind::WORDS,
                &rows([(0, Mind::default().to_words())]),
            )
            .with(
                Walker::NAME,
                Walker::WORDS,
                &rows([(0, Walker::default().to_words())]),
            )
            .with(Heard::NAME, Heard::WORDS, &heard)
            .with(
                Mood::NAME,
                Mood::WORDS,
                &rows([(0, Mood::default().to_words())]),
            )
            .with(Regard::NAME, Regard::WORDS, &regards)
            .run(60, &{
                // Its own settings, regard not fading nor capped, that
                // what is heard shows alone.
                let mut config = tuning::given::config("feel");
                config.insert("fade".to_string(), 0);
                config.insert("regards".to_string(), 0);
                config
            })
            .unwrap();
        let spawned = spawned(&ran.commands)
            .iter()
            .map(|(_, words)| Regard::read(words))
            .collect();
        let regard = ran.value(Regard::NAME, 40).map(Regard::read);
        (
            Mood::read(ran.value(Mood::NAME, 0).unwrap()),
            regard,
            spawned,
        )
    }

    /// What dwarf 0 heard dwarf 1 say last tick, of `topic`, about dwarf 2
    /// with `feeling`.
    fn said(topic: u32, feeling: i32) -> Heard {
        Heard {
            who: Entity::new(0, 0),
            speaker: Entity::new(1, 0),
            topic,
            about: Entity::new(2, 0),
            feeling,
            said: u32::MAX - 1,
            ..Heard::default()
        }
    }

    /// What dwarf 0 feels for dwarf 1.
    fn feels(warmth: i32) -> (u32, Regard) {
        (
            40,
            Regard {
                who: Entity::new(0, 0),
                whom: Entity::new(1, 0),
                warmth,
                through: Entity::NONE,
                ..Regard::default()
            },
        )
    }

    #[test]
    fn talk_heard_warms_a_dwarf_to_the_speaker() {
        let (_, regard, _) = feel(&[said(CHAT_TALK, 0)], &[feels(0)]);
        let warm_chat = tuning::given::setting("feel", "warm_chat").unwrap();
        assert_eq!(i64::from(regard.unwrap().warmth), warm_chat);
    }

    #[test]
    fn talk_heard_cheers_a_dwarf() {
        let (mood, _, _) = feel(&[said(CHAT_TALK, 0)], &[]);
        let chatted = tuning::given::setting("feel", "chatted").unwrap();
        assert_eq!(i64::from(mood.level), chatted);
    }

    #[test]
    fn gossip_moves_a_dwarf_part_of_the_way_the_speaker_feels_unless_it_thinks_ill_of_it() {
        // One `hearsay`th of the way (D-408: a third, friends talking
        // every third turn).
        let hearsay =
            i32::try_from(colony_core::tuning::given::setting("feel", "hearsay").unwrap()).unwrap();
        let (_, _, believed) = feel(&[said(GOSSIP, 500)], &[feels(0)]);
        let (_, _, doubted) = feel(&[said(GOSSIP, 500)], &[feels(-1)]);
        let about = |regards: Vec<Regard>| {
            regards
                .iter()
                .map(|regard| (regard.whom.slot, regard.warmth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (about(believed), about(doubted)),
            (vec![(2, 500 / hearsay)], vec![])
        );
    }

    /// Dwarf 0 at (1, 1) holds mushroom 6 in hand 5; dwarf 1 lies spent
    /// at (30, 1), far out of sight, and cried for help if `cried`. What
    /// dwarf 0 sets out to do, and for whom.
    fn hearing(cried: bool) -> (u32, u32) {
        let walker = |x| {
            Walker {
                x,
                y: 1,
                ..Walker::default()
            }
            .to_words()
        };
        // The catalogue: mushrooms, at 60, are food; 6 is one, in hand 5.
        let mushroom = Kind {
            number: MUSHROOM,
            ..Kind::default()
        };
        let one = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let cry = Heard {
            who: Entity::new(0, 0),
            speaker: Entity::new(1, 0),
            topic: HELP,
            about: Entity::new(1, 0),
            said: u32::MAX - 10,
            ..Heard::default()
        }
        .to_words();
        let dwarf = Mind::default().to_words();
        let to = Destination::default().to_words();
        let mut columns: Vec<Column> = vec![
            (
                Walker::NAME,
                Walker::WORDS,
                rows([(0, walker(1)), (1, walker(30))]),
            ),
            (Kind::NAME, Kind::WORDS, rows([(60, mushroom.to_words())])),
            (Stack::NAME, Stack::WORDS, rows([(6, one.to_words())])),
            (
                Edible::NAME,
                Edible::WORDS,
                rows([(60, Edible::default().to_words())]),
            ),
            (
                Attached::NAME,
                Attached::WORDS,
                rows([(5, link(0, 1)), (6, link(5, 2))]),
            ),
            ("Hand", 0, rows([(5, Vec::new())])),
            (
                Energy::NAME,
                Energy::WORDS,
                rows([(1, Energy { amount: 0, most: 9 }.to_words())]),
            ),
            (
                Heard::NAME,
                Heard::WORDS,
                if cried {
                    rows([(50, cry)]).to_vec()
                } else {
                    Vec::new()
                },
            ),
            (
                Mind::NAME,
                Mind::WORDS,
                rows([(0, dwarf.clone()), (1, dwarf)]),
            ),
            (
                Destination::NAME,
                Destination::WORDS,
                rows([(0, to.clone()), (1, to)]),
            ),
            (Grip::NAME, Grip::WORDS, rows([(5, IDLE.to_words())])),
            (
                Thought::NAME,
                Thought::WORDS,
                rows([(0, Thought::default().to_words())]),
            ),
        ];
        // The ground known, that it weighs places there (D-293).
        let known = |cx: u32| {
            [cx, 0, 0]
                .into_iter()
                .chain(std::iter::repeat_n(0xFFFF, 16))
                .collect::<Vec<u32>>()
        };
        columns.push((
            Known::NAME,
            Known::WORDS,
            rows([(70, known(0)), (71, known(1))]),
        ));
        columns.extend(minds());
        let dwarves = think_then_act(&columns, &[0, 1], 60);
        let dwarf = Mind::read(&dwarves[0].1);
        (dwarf.task, dwarf.aid.slot)
    }

    /// A component's column for a [`Run`]: its name, words a value, rows.
    type Column = (&'static str, usize, Vec<(u32, Vec<u32>)>);

    /// The colony's own minds (D-117): rules, steps, habits, branches
    /// and senses, from slot 1000 on.
    fn minds() -> Vec<Column> {
        let (senses, rules, habits, branches, steps) = policy::colony_parts();
        let from = |words: Vec<Vec<u32>>| -> Vec<(u32, Vec<u32>)> { (1000..).zip(words).collect() };
        vec![
            (
                Rule::NAME,
                Rule::WORDS,
                from(rules.iter().map(Rule::to_words).collect()),
            ),
            (
                Op::NAME,
                Op::WORDS,
                from(steps.iter().map(Op::to_words).collect()),
            ),
            (
                Habit::NAME,
                Habit::WORDS,
                from(habits.iter().map(Habit::to_words).collect()),
            ),
            (
                Branch::NAME,
                Branch::WORDS,
                from(branches.iter().map(Branch::to_words).collect()),
            ),
            (
                Sense::NAME,
                Sense::WORDS,
                from(senses.iter().map(Sense::to_words).collect()),
            ),
        ]
    }

    /// `think` over `columns`, then `tasks`, with the intents of
    /// `dwarves` that it chose (D-131): the Mind column `tasks` leaves.
    fn think_then_act(columns: &[Column], dwarves: &[u32], slots: u32) -> Vec<(u32, Vec<u32>)> {
        fn given<'a>(run: Run<'a>, columns: &[Column]) -> Run<'a> {
            columns
                .iter()
                .fold(run, |run, (name, words, rows)| run.with(name, *words, rows))
        }
        let none = Intent::default().to_words();
        let chose: Vec<(u32, Vec<u32>)> =
            dwarves.iter().map(|&dwarf| (dwarf, none.clone())).collect();
        let think = system("think");
        let thought = given(Run::of(think.as_ref()), columns)
            .with(Intent::NAME, Intent::WORDS, &chose)
            .run(slots, &tuning::given::config("think"))
            .unwrap();
        let intents: Vec<(u32, Vec<u32>)> = dwarves
            .iter()
            .filter_map(|&dwarf| Some((dwarf, thought.value(Intent::NAME, dwarf)?.to_vec())))
            .collect();
        let tasks = system("tasks");
        let acted = given(Run::of(tasks.as_ref()), columns)
            .with(Intent::NAME, Intent::WORDS, &intents)
            .run(slots, &tuning::given::config("tasks"))
            .unwrap();
        dwarves
            .iter()
            .filter_map(|&dwarf| Some((dwarf, acted.value(Mind::NAME, dwarf)?.to_vec())))
            .collect()
    }

    #[test]
    fn jobs_worked_out_side_by_side_come_back_in_order() {
        // Enough jobs for threads of their own, and too few.
        let many: Vec<u32> = (0..1000).collect();
        let squared = side_by_side(&many, |&job| job * job);
        assert_eq!(
            squared,
            many.iter().map(|&job| job * job).collect::<Vec<_>>()
        );
        assert_eq!(side_by_side(&[3_u32], |&job| job + 1), vec![4]);
    }

    #[test]
    fn a_dwarf_thinks_again_only_on_its_turn() {
        // Thinking every other tick, at tick 0, dwarf 1, which has chosen
        // already, keeps what it chose; dwarf 2 thinks.
        let dwarf = Mind::default().to_words();
        let chose = Intent {
            ready: true,
            task: SLEEP,
            ..Intent::default()
        }
        .to_words();
        let mut every = tuning::given::config("think");
        every.insert("think_every".to_string(), 2);
        let think = system("think");
        let ran = Run::of(think.as_ref())
            .with(
                Mind::NAME,
                Mind::WORDS,
                &rows([(1, dwarf.clone()), (2, dwarf)]),
            )
            .with(
                Intent::NAME,
                Intent::WORDS,
                &rows([(1, chose.clone()), (2, chose.clone())]),
            )
            .run(4, &every)
            .unwrap();
        assert_eq!(ran.value(Intent::NAME, 1).unwrap(), chose.as_slice());
    }

    #[test]
    fn a_dwarf_with_food_goes_to_feed_one_it_heard_cry_out_but_cannot_see() {
        assert_ne!(hearing(false).0, FEED);
        assert_eq!(hearing(true), (FEED, 1));
    }

    /// The market's larder, as the composition gives it (D-390).
    fn larder() -> Larder {
        Larder::of(tuning::given::of("market")).unwrap()
    }

    #[test]
    fn a_meal_costs_more_the_fewer_the_larder_holds() {
        assert_eq!(
            (
                larder().price(larder().most),
                larder().price(larder().most - 1)
            ),
            (larder().price, larder().price + larder().scarcity)
        );
    }

    /// Runs `market` for market 0, its larder `larder` holding `meals`
    /// meals, so many ticks before it restocks: its Market after, and
    /// how many meals it brought.
    fn trade(restock: u32, larder: u32, meals: u32) -> (Market, usize) {
        let market = Market {
            price: 0,
            restock,
            larder: Entity::new(larder, 0),
            till: Entity::NONE,
        }
        .to_words();
        let inside = Attached {
            to: Entity::new(larder, 0),
            how: INSIDE,
        }
        .to_words();
        let held: Vec<(u32, &[u32])> = (1..=meals).map(|slot| (slot, inside.as_slice())).collect();
        // The catalogue: meals, at 60, are food.
        let meal = Kind {
            number: MEAL,
            ..Kind::default()
        };
        let held: Vec<(u32, Vec<u32>)> = held
            .iter()
            .map(|(slot, words)| (*slot, words.to_vec()))
            .collect();
        let market_system = system("market");
        let ran = Run::of(market_system.as_ref())
            .with(Attached::NAME, Attached::WORDS, &held)
            .with(Kind::NAME, Kind::WORDS, &rows([(60, meal.to_words())]))
            .with(
                Edible::NAME,
                Edible::WORDS,
                &rows([(60, Edible::default().to_words())]),
            )
            .with(Market::NAME, Market::WORDS, &rows([(0, market.to_vec())]))
            .run(10, &tuning::given::config("market"))
            .unwrap();
        // Nothing in the till to carry off: any command is a meal brought.
        let brought = ran.commands.len();
        (Market::read(ran.value(Market::NAME, 0).unwrap()), brought)
    }

    #[test]
    fn the_trader_brings_no_meal_from_nowhere_when_it_is_time_to() {
        // The caravan's time comes round, but it brings no meal: what
        // the stall sells is what the dwarves made (D-339).
        let (waiting, none) = trade(2, 9, 0);
        let (restocked, brought) = trade(1, 9, 0);
        assert_eq!((waiting.restock, none), (1, 0));
        assert_eq!((restocked.restock, brought), (larder().restock, 0));
    }

    #[test]
    fn the_trader_prices_a_meal_by_how_many_its_larder_holds() {
        let (market, _) = trade(2, 9, 2);
        assert_eq!(market.price, larder().price(2));
    }

    #[test]
    fn the_price_is_the_larders_at_the_caravans_time() {
        let (market, _) = trade(1, 9, 2);
        assert_eq!(market.price, larder().price(2));
    }

    #[test]
    fn a_larder_that_is_gone_gets_no_meals() {
        let (market, brought) = trade(1, 99, 0);
        assert_eq!((market.price, brought), (larder().price(0), 0));
    }
}
